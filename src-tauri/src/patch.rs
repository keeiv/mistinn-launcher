//! A new jar made out of the one already here. A release of the mod changes a few megabytes of a jar of more than a
//! hundred, most of it sound that stays as it was, so only the parts that changed are fetched: the new jar's own list
//! of its files first, which lies at its end, then whatever the old jar does not hold byte for byte.
//!
//! A file is known by what is in it, whatever it is called and whoever packed it: the built-in jar may come from
//! another computer's tools than the release. Only its packed bytes are copied, and the few words in front of them
//! are written anew as the new jar's list has them.
//!
//! Nothing here is taken on trust. What comes out is checked against the SHA-256 of the whole release like any other
//! download, and whoever asks fetches the whole jar when it does not match or cannot be made.

use crate::net;
use anyhow::{bail, ensure, Context, Result};
use futures::stream::{self, StreamExt, TryStreamExt};
use std::collections::HashMap;
use std::ops::Range;

/// How much of the jar's end is asked for first: the list of some fifteen thousand files and more.
const TAIL: u64 = 2 * 1024 * 1024;
/// Two parts to fetch with no more than this between them are fetched as one: an answer costs more than the bytes.
const NEAR: usize = 64 * 1024;
/// How many parts are fetched at once.
const PARALLEL: usize = 8;
/// With more parts than this, or more than half of the jar to fetch, the whole jar is no slower.
const MOST_PARTS: usize = 200;

/// The four bytes a zip's end record begins with.
const END: &[u8] = b"PK\x05\x06";
/// How long the end record is, without the comment it may carry.
const END_LENGTH: usize = 22;
/// The four bytes one file's entry in a zip's list begins with.
const ENTRY: &[u8] = b"PK\x01\x02";
/// How long an entry is before the file's name.
const ENTRY_LENGTH: usize = 46;
/// The four bytes a file's own header in a zip begins with.
const HEADER: &[u8] = b"PK\x03\x04";
/// How long that header is before the file's name.
const HEADER_LENGTH: usize = 30;
/// The mark of a file whose sizes come after it, and not in its header.
const SIZES_AFTER: u8 = 1 << 3;

/// What a file is known by: how it is packed, the check sum of what is in it, and its size packed and unpacked.
type Content = (usize, usize, usize, usize);

/// One file of a zip, as the zip's list tells of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
	/// The words both its entry and its own header have: version, marks, packing, time, sizes and name length.
	told: Vec<u8>,
	name: Vec<u8>,
	content: Content,
	/// Whether its header may say more than the list does (times to the second, owners), which cannot be known from here.
	more: bool,
	/// The bytes it takes up in the zip, its own header with it.
	at: Range<usize>,
}

impl Piece {
	/// The header in front of this file's packed bytes; none when it cannot be told from the list alone.
	fn header(&self) -> Option<Vec<u8>> {
		let plain = !self.more && self.told[2] & SIZES_AFTER == 0;
		let header = [HEADER, &self.told, &[0, 0], &self.name].concat();
		(plain && header.len() + self.content.2 == self.at.len()).then_some(header)
	}
}

/// A little-endian number of two bytes, or of four.
fn number(bytes: &[u8], at: usize, length: usize) -> Result<usize> {
	let part = bytes.get(at..at + length).context("the zip ends too soon")?;
	Ok(part.iter().rev().fold(0, |sum, b| sum << 8 | usize::from(*b)))
}

/// Where the list of a zip's files begins, read from the zip's end; `tail` is the last part of a zip this long.
fn list_start(tail: &[u8], length: usize) -> Result<usize> {
	let end = tail.windows(4).rposition(|w| w == END).context("no end record")?;
	ensure!(tail.len() - end >= END_LENGTH, "the end record is cut short");
	let (size, start) = (number(tail, end + 12, 4)?, number(tail, end + 16, 4)?);
	// larger zips keep their numbers elsewhere, and no jar of the mod is one
	ensure!(start != 0xffff_ffff && size != 0xffff_ffff, "a zip64");
	ensure!(
		start + size + (tail.len() - end) == length,
		"the list is not where it is said to be"
	);
	Ok(start)
}

/// The files of a zip in the order they lie in it. `list` is the zip from the start of its list, which lies at `start`.
fn pieces(list: &[u8], start: usize) -> Result<Vec<Piece>> {
	let mut found: Vec<(usize, Piece)> = vec![];
	let mut at = 0;
	while list.get(at..at + 4) == Some(ENTRY) {
		let (name, extra, comment) = (number(list, at + 28, 2)?, number(list, at + 30, 2)?, number(list, at + 32, 2)?);
		let lies = number(list, at + 42, 4)?;
		let words = at + ENTRY_LENGTH;
		let next = words + name + extra + comment;
		ensure!(next <= list.len() && lies < start, "an entry of the list is cut short");
		let piece = Piece {
			told: list[at + 6..at + 30].to_vec(),
			name: list[words..words + name].to_vec(),
			content: (
				number(list, at + 10, 2)?,
				number(list, at + 16, 4)?,
				number(list, at + 20, 4)?,
				number(list, at + 24, 4)?,
			),
			more: extra > 0,
			at: lies..lies,
		};
		found.push((lies, piece));
		at = next;
	}
	ensure!(list.get(at..at + 4) == Some(END), "the list does not end where it should");
	found.sort_by_key(|(lies, _)| *lies);
	let ends: Vec<usize> = found.iter().skip(1).map(|(lies, _)| *lies).chain([start]).collect();
	Ok(found
		.into_iter()
		.zip(ends)
		.map(|((lies, piece), end)| Piece { at: lies..end, ..piece })
		.collect())
}

/// Where the packed bytes of each file of a zip lie in it, by what is in them.
fn contents(zip: &[u8]) -> Result<HashMap<Content, Range<usize>>> {
	let start = list_start(zip, zip.len())?;
	let mut found = HashMap::new();
	for piece in pieces(&zip[start..], start)? {
		let at = piece.at.start;
		ensure!(zip.get(at..at + 4) == Some(HEADER), "a file is not where the list has it");
		let begins = at + HEADER_LENGTH + number(zip, at + 26, 2)? + number(zip, at + 28, 2)?;
		let ends = begins + piece.content.2;
		ensure!(ends <= start, "a file is cut short");
		found.insert(piece.content, begins..ends);
	}
	Ok(found)
}

/// How to make a jar: the files the old one holds, each with its new header, where its packed bytes lie in the old jar
/// and where the two go in the new one; and what of the new jar to fetch.
#[derive(Debug, Default)]
struct Plan {
	copy: Vec<(Vec<u8>, Range<usize>, usize)>,
	fetch: Vec<Range<usize>>,
}

/// Works out which files of the new jar the old one holds already.
fn plan(here: &HashMap<Content, Range<usize>>, new: &[Piece]) -> Plan {
	let mut plan = Plan::default();
	let mut upto = 0;
	for piece in new {
		// whatever lies before the first file is fetched with it
		let from = std::mem::replace(&mut upto, piece.at.end);
		let held = here.get(&piece.content).filter(|_| from == piece.at.start).cloned();
		if let (Some(bytes), Some(header)) = (held, piece.header()) {
			plan.copy.push((header, bytes, piece.at.start));
			continue;
		}
		match plan.fetch.last_mut() {
			Some(last) if from - last.end <= NEAR => last.end = piece.at.end,
			_ => plan.fetch.push(from..piece.at.end),
		}
	}
	plan
}

/// The bytes of `url` in `range`; whatever does not send just those is refused.
async fn part(url: &str, range: Range<usize>) -> Result<Vec<u8>> {
	let response = net::client()
		.get(url)
		.header("Range", format!("bytes={}-{}", range.start, range.end - 1))
		.send()
		.await
		.with_context(|| format!("GET {url}"))?;
	ensure!(
		response.status().as_u16() == 206,
		"{url} answered {} to a part of it",
		response.status()
	);
	let bytes = response.bytes().await?.to_vec();
	ensure!(bytes.len() == range.len(), "{} bytes for a part of {}", bytes.len(), range.len());
	Ok(bytes)
}

/// The jar at `url`, `length` bytes long, made out of `old` and the parts of it that `old` does not hold, and how much
/// had to be fetched for it. The caller checks that it is the right one.
pub async fn make(url: &str, length: u64, old: &[u8]) -> Result<(Vec<u8>, u64)> {
	let end = usize::try_from(length)?;
	let tail_start = usize::try_from(length.saturating_sub(TAIL))?;
	// the release's address leads on to where the file lies, for a while: the parts are asked for there
	let first = net::client()
		.get(url)
		.header("Range", format!("bytes={tail_start}-{}", end - 1))
		.send()
		.await
		.with_context(|| format!("GET {url}"))?;
	ensure!(first.status().as_u16() == 206, "{url} answered {} to a part of it", first.status());
	let lies = first.url().to_string();
	let mut tail = first.bytes().await?.to_vec();
	ensure!(tail.len() == end - tail_start, "{} bytes for the end of the jar", tail.len());
	let mut fetched = tail.len();
	let start = list_start(&tail, end)?;
	let mut from = tail_start;
	if start < from {
		let mut whole = part(&lies, start..from).await?;
		fetched += whole.len();
		whole.append(&mut tail);
		(tail, from) = (whole, start);
	}

	let plan = plan(&contents(old)?, &pieces(&tail[start - from..], start)?);
	let wanted: usize = plan.fetch.iter().map(Range::len).sum();
	if plan.fetch.len() > MOST_PARTS || wanted > end / 2 {
		bail!("{} parts, {wanted} bytes: no better than the whole", plan.fetch.len());
	}

	let mut jar = vec![0; end];
	jar[from..].copy_from_slice(&tail);
	for (header, bytes, to) in plan.copy {
		let begins = to + header.len();
		jar[to..begins].copy_from_slice(&header);
		jar[begins..begins + bytes.len()].copy_from_slice(&old[bytes]);
	}
	// what the end of the jar already brought along is not asked for again
	let parts = plan.fetch.into_iter().filter(|r| r.start < from).map(|r| r.start..r.end.min(from));
	let got: Vec<(usize, Vec<u8>)> = stream::iter(parts)
		.map(|range| {
			let lies = &lies;
			async move { Ok::<_, anyhow::Error>((range.start, part(lies, range).await?)) }
		})
		.buffer_unordered(PARALLEL)
		.try_collect()
		.await?;
	for (to, bytes) in got {
		fetched += bytes.len();
		jar[to..to + bytes.len()].copy_from_slice(&bytes);
	}
	Ok((jar, fetched as u64))
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::io::Write;
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	/// A zip of these files, each as it is given.
	fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
		let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
		for (name, bytes) in files {
			zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
			zip.write_all(bytes).unwrap();
		}
		zip.finish().unwrap().into_inner()
	}

	/// Bytes that do not pack, so that a file of them takes its room.
	fn noise(seed: u64, length: usize) -> Vec<u8> {
		let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
		std::iter::repeat_with(|| {
			x ^= x << 13;
			x ^= x >> 7;
			x ^= x << 17;
			x.to_le_bytes()[3]
		})
		.take(length)
		.collect()
	}

	/// Serves one file to whoever asks, parts of it when `parts` is on, and gives its address.
	async fn serve(file: Vec<u8>, parts: bool) -> String {
		let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
		let url = format!("http://{}/mod.jar", listener.local_addr().unwrap());
		tokio::spawn(async move {
			while let Ok((mut socket, _)) = listener.accept().await {
				let file = file.clone();
				tokio::spawn(async move {
					let mut asked = vec![];
					while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
						let mut some = [0; 1024];
						match socket.read(&mut some).await {
							Ok(n) if n > 0 => asked.extend_from_slice(&some[..n]),
							_ => return,
						}
					}
					let text = String::from_utf8_lossy(&asked).to_lowercase();
					let range = text.lines().find_map(|l| l.strip_prefix("range: bytes=")?.trim().split_once('-'));
					let (status, body) = match range {
						Some((a, b)) if parts => ("206 Partial Content", &file[a.parse().unwrap()..=b.parse::<usize>().unwrap()]),
						_ => ("200 OK", &file[..]),
					};
					let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
					let _ = socket.write_all(head.as_bytes()).await;
					let _ = socket.write_all(body).await;
				});
			}
		});
		url
	}

	#[tokio::test]
	async fn a_jar_is_made_of_the_old_one_and_what_changed() {
		let (song, other, new) = (noise(1, 4_000_000), noise(2, 3_000_000), noise(3, 200_000));
		let old = zip(&[
			("song.ogg", &song),
			("a.class", b"old code"),
			("gone.txt", b"gone"),
			("other.ogg", &other),
		]);
		let now = zip(&[
			("a.class", b"new code, and longer"),
			("song.ogg", &song),
			("added.ogg", &new),
			("other.ogg", &other),
			("z.txt", b"last"),
		]);
		let url = serve(now.clone(), true).await;
		let (made, fetched) = make(&url, now.len() as u64, &old).await.unwrap();
		assert!(made == now, "the same bytes");
		assert!(fetched < 2_500_000, "{fetched} of {}", now.len());
	}

	#[tokio::test]
	async fn a_list_longer_than_the_end_asked_for_is_fetched_whole() {
		// names so long that the list alone is more than is asked for at first
		let names: Vec<String> = (0..400).map(|i| format!("{i}-{}", "n".repeat(6000))).collect();
		let big = noise(4, 6_000_000);
		let mut files: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), b"x".as_slice())).collect();
		files.push(("big.ogg", &big));
		let old = zip(&files);
		files.push(("new.txt", b"new"));
		let now = zip(&files);
		let url = serve(now.clone(), true).await;
		let (made, _) = make(&url, now.len() as u64, &old).await.unwrap();
		assert!(made == now, "the same bytes");
	}

	#[tokio::test]
	async fn where_it_is_no_use_it_says_so() {
		let (song, other) = (noise(5, 3_000_000), noise(6, 3_000_000));
		let now = zip(&[("song.ogg", &song)]);
		// a server that sends no parts, an old jar that is something else, and one that is no jar at all
		let whole = serve(now.clone(), false).await;
		assert!(make(&whole, now.len() as u64, &now).await.is_err());
		let parts = serve(now.clone(), true).await;
		assert!(make(&parts, now.len() as u64, &zip(&[("other.ogg", &other)])).await.is_err());
		assert!(make(&parts, now.len() as u64, b"not a zip").await.is_err());
		assert!(make(&parts, now.len() as u64 - 1, &now).await.is_err());
	}

	#[tokio::test]
	async fn a_file_is_known_by_what_is_in_it() {
		let (song, other) = (noise(7, 3_000_000), noise(8, 3_000_000));
		// the same songs packed by other tools, at another time, one of them under another name
		let mut old = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
		let time = zip::DateTime::from_date_and_time(2020, 5, 4, 3, 2, 0).unwrap();
		let packed = zip::write::SimpleFileOptions::default()
			.last_modified_time(time)
			.unix_permissions(0o600);
		for (name, bytes) in [("old/name.ogg", &song), ("other.ogg", &other)] {
			old.start_file(name, packed).unwrap();
			old.write_all(bytes).unwrap();
		}
		let old = old.finish().unwrap().into_inner();
		let now = zip(&[("song.ogg", &song), ("other.ogg", &other), ("new.txt", b"new")]);
		let url = serve(now.clone(), true).await;
		let (made, fetched) = make(&url, now.len() as u64, &old).await.unwrap();
		assert!(made == now, "the same bytes");
		assert!(fetched <= TAIL, "nothing but the end was asked for: {fetched}");
	}

	#[test]
	fn a_header_that_says_more_than_the_list_is_not_written_from_it() {
		let piece = |more: bool, marks: u8| Piece {
			told: [&[20, 0, marks, 8], [0; 20].as_slice()].concat(),
			name: b"a".to_vec(),
			content: (8, 1, 69, 200),
			more,
			at: 0..100,
		};
		let here = HashMap::from([((8, 1, 69, 200), 0..69)]);
		assert_eq!(plan(&here, &[piece(false, 0)]).fetch, Vec::<Range<usize>>::new());
		assert_eq!(plan(&here, &[piece(true, 0)]).fetch, vec![0..100]);
		assert_eq!(plan(&here, &[piece(false, 8)]).fetch, vec![0..100]);
	}
}

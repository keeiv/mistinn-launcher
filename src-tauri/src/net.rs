//! Downloads: one shared HTTP client, files checked against their SHA-1, many at once. A file that matched once is
//! not read again until it changes: see `verified`.

use crate::{paths, verified};
use anyhow::{bail, Context, Result};
use futures::stream::{self, StreamExt};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

/// How the launcher names itself to the services it calls.
pub const USER_AGENT: &str = concat!(
	"MistinnLauncher/",
	env!("CARGO_PKG_VERSION"),
	" (+https://moriteahouse.shizune.life)"
);
/// How many files are downloaded at once.
const PARALLEL: usize = 16;
/// How long a service may take over a question it has answered before; after that the last answer is used.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);
/// How many times a download is tried before giving up.
const RETRIES: usize = 3;

/// The one HTTP client every request goes through.
pub fn client() -> &'static reqwest::Client {
	static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
	CLIENT.get_or_init(|| {
		reqwest::Client::builder()
			.user_agent(USER_AGENT)
			.connect_timeout(std::time::Duration::from_secs(15))
			.timeout(std::time::Duration::from_secs(300))
			.build()
			.expect("http client")
	})
}

/// Fetches and parses a JSON document.
pub async fn json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T> {
	let response = client().get(url).send().await.with_context(|| format!("GET {url}"))?;
	if !response.status().is_success() {
		bail!("GET {url}: HTTP {}", response.status());
	}
	response.json::<T>().await.with_context(|| format!("JSON from {url}"))
}

/// Fetches a JSON document and keeps it. When nobody answers, or not in time, the last answer stands in, so that what
/// is installed can be played with no network at all, or while one of the services is away.
pub async fn remembered(url: &str) -> Result<Value> {
	remembered_in(&paths::answers(), url).await
}

/// [`remembered`], with the answers kept in `folder`.
async fn remembered_in(folder: &Path, url: &str) -> Result<Value> {
	let file = folder.join(format!("{}.json", hex::encode(Sha1::digest(url))));
	let last = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
	let Some(last) = last else {
		let answer = json::<Value>(url).await?;
		keep(&file, &answer);
		return Ok(answer);
	};
	match tokio::time::timeout(PATIENCE, json::<Value>(url)).await {
		Ok(Ok(answer)) => {
			if answer != last {
				keep(&file, &answer);
			}
			Ok(answer)
		}
		_ => Ok(last),
	}
}

/// Writes an answer down, whole or not at all. One that cannot be written is only asked for again next time.
fn keep(file: &Path, answer: &Value) {
	let partial = file.with_extension("part");
	if let Some(folder) = file.parent() {
		let _ = std::fs::create_dir_all(folder);
	}
	if std::fs::write(&partial, answer.to_string()).is_ok() {
		let _ = std::fs::rename(&partial, file);
	}
}

/// One file to fetch. `sha1` is checked when given; an existing file that matches is kept.
#[derive(Clone, Debug)]
pub struct Download {
	pub url: String,
	pub path: PathBuf,
	pub sha1: Option<String>,
}

/// The SHA-1 of a file, in hex; `None` when it cannot be read.
pub fn sha1_of(path: &Path) -> Option<String> {
	let bytes = std::fs::read(path).ok()?;
	Some(hex::encode(Sha1::digest(&bytes)))
}

/// Whether the file is already there (and matches its SHA-1, when one is known). A file that matched before and has
/// not changed since is not read again.
fn is_current(item: &Download) -> bool {
	match (&item.sha1, item.path.exists()) {
		(_, false) => false,
		(Some(expected), true) => {
			if verified::knows(&item.path, expected) {
				return true;
			}
			let matches = sha1_of(&item.path).is_some_and(|h| h.eq_ignore_ascii_case(expected));
			if matches {
				verified::note(&item.path, expected);
			}
			matches
		}
		(None, true) => true,
	}
}

/// Downloads one file unless it is already current, retrying a few times.
async fn fetch_one(item: &Download) -> Result<()> {
	if is_current(item) {
		return Ok(());
	}
	let mut last = None;
	for attempt in 0..RETRIES {
		match fetch_attempt(item).await {
			Ok(()) => return Ok(()),
			Err(e) => {
				last = Some(e);
				tokio::time::sleep(std::time::Duration::from_millis(500 * (attempt as u64 + 1))).await;
			}
		}
	}
	Err(last.unwrap())
}

/// One try at a download: checked against its SHA-1 and written in place only when whole.
async fn fetch_attempt(item: &Download) -> Result<()> {
	let response = client().get(&item.url).send().await.with_context(|| format!("GET {}", item.url))?;
	if !response.status().is_success() {
		bail!("GET {}: HTTP {}", item.url, response.status());
	}
	let bytes = response.bytes().await?;
	if let Some(expected) = &item.sha1 {
		let got = hex::encode(Sha1::digest(&bytes));
		if !got.eq_ignore_ascii_case(expected) {
			bail!("{}: checksum {got} does not match {expected}", item.url);
		}
	}
	if let Some(parent) = item.path.parent() {
		tokio::fs::create_dir_all(parent).await?;
	}
	// write beside the target, then move into place, so a broken download never looks finished
	let mut partial = item.path.clone().into_os_string();
	partial.push(".part");
	let partial = PathBuf::from(partial);
	tokio::fs::write(&partial, &bytes).await?;
	tokio::fs::rename(&partial, &item.path).await?;
	if let Some(expected) = &item.sha1 {
		verified::note(&item.path, expected);
	}
	Ok(())
}

/// Fetches every item, `PARALLEL` at a time, reporting (done, total) as it goes.
pub async fn fetch_all(items: Vec<Download>, progress: impl Fn(usize, usize) + Send + Sync + 'static) -> Result<()> {
	let total = items.len();
	let done = Arc::new(AtomicUsize::new(0));
	let progress = Arc::new(progress);
	progress(0, total);
	let results: Vec<Result<()>> = stream::iter(items)
		.map(|item| {
			let done = done.clone();
			let progress = progress.clone();
			async move {
				let result = fetch_one(&item).await;
				let n = done.fetch_add(1, Ordering::SeqCst) + 1;
				progress(n, total);
				result
			}
		})
		.buffer_unordered(PARALLEL)
		.collect()
		.await;
	verified::save();
	let failures: Vec<String> = results
		.into_iter()
		.filter_map(std::result::Result::err)
		.map(|e| format!("{e:#}"))
		.collect();
	if !failures.is_empty() {
		bail!("{} of {total} downloads failed; first: {}", failures.len(), failures[0]);
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	/// A service that answers as many questions as it is given answers, then is gone.
	async fn service(answers: Vec<&'static str>) -> (String, tokio::task::JoinHandle<()>) {
		let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
		let url = format!("http://{}/list", listener.local_addr().unwrap());
		let gone = tokio::spawn(async move {
			for answer in answers {
				let (mut asked, _) = listener.accept().await.unwrap();
				let mut question = [0; 2048];
				let _ = asked.read(&mut question).await.unwrap();
				let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
				asked.write_all(format!("{head}{answer}").as_bytes()).await.unwrap();
			}
		});
		(url, gone)
	}

	/// The newest answer is used while there is one; once nobody answers, the last one is.
	#[tokio::test]
	async fn the_last_answer_stands_in() {
		let folder = std::env::temp_dir().join(format!("mistinn-answers-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&folder);
		let (url, gone) = service(vec!["[1]", "[2]", "<html>sign in to the hotel</html>"]).await;
		assert_eq!(remembered_in(&folder, &url).await.unwrap(), serde_json::json!([1]));
		assert_eq!(remembered_in(&folder, &url).await.unwrap(), serde_json::json!([2]));
		// a page that is not an answer is not kept as one
		assert_eq!(remembered_in(&folder, &url).await.unwrap(), serde_json::json!([2]));
		gone.await.unwrap();
		assert_eq!(remembered_in(&folder, &url).await.unwrap(), serde_json::json!([2]));
		// another question was never answered, and nothing stands in for it
		assert!(remembered_in(&folder, &format!("{url}/other")).await.is_err());
		let _ = std::fs::remove_dir_all(&folder);
	}
}

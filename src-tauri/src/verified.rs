//! Files already checked against their SHA-1, so a start does not read every one of them again.
//!
//! A game's assets and libraries are thousands of files, each named by its hash. Checking them means reading
//! all of it, half a gigabyte and more, before every start, though almost none ever change. This keeps, for
//! each file that matched, its size and the time it last changed: while both are as they were the file is
//! taken as checked, and it is read again as soon as either differs. The record guards against broken
//! downloads and files changed by accident; it is not a seal against someone meaning to change them.

use crate::paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

/// What a file looked like when it matched its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
	size: u64,
	/// When it last changed, in milliseconds since 1970.
	changed: u64,
	sha1: String,
}

/// The files that matched, by path.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Verified {
	#[serde(default)]
	files: HashMap<String, Seen>,
	#[serde(skip)]
	dirty: bool,
}

/// A file's size and the time it last changed, or none when it cannot be read.
fn look(path: &Path) -> Option<(u64, u64)> {
	let meta = std::fs::metadata(path).ok()?;
	let changed = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
	Some((meta.len(), u64::try_from(changed).ok()?))
}

impl Verified {
	/// Whether `path` matched `sha1` before and has not changed since.
	pub fn knows(&self, path: &Path, sha1: &str) -> bool {
		let Some(seen) = self.files.get(path.to_string_lossy().as_ref()) else {
			return false;
		};
		seen.sha1.eq_ignore_ascii_case(sha1) && look(path) == Some((seen.size, seen.changed))
	}

	/// Writes down that `path` matches `sha1` as it is now.
	pub fn note(&mut self, path: &Path, sha1: &str) {
		if let Some((size, changed)) = look(path) {
			let seen = Seen {
				size,
				changed,
				sha1: sha1.to_ascii_lowercase(),
			};
			if self.files.insert(path.to_string_lossy().into_owned(), seen.clone()) != Some(seen) {
				self.dirty = true;
			}
		}
	}
}

/// The record every download goes through, read from its file the first time.
fn record() -> &'static Mutex<Verified> {
	static RECORD: OnceLock<Mutex<Verified>> = OnceLock::new();
	RECORD.get_or_init(|| {
		let read = std::fs::read_to_string(paths::verified_file())
			.ok()
			.and_then(|t| serde_json::from_str(&t).ok())
			.unwrap_or_default();
		Mutex::new(read)
	})
}

/// Whether `path` matched `sha1` before and has not changed since.
pub fn knows(path: &Path, sha1: &str) -> bool {
	record().lock().is_ok_and(|r| r.knows(path, sha1))
}

/// Writes down that `path` matches `sha1` as it is now.
pub fn note(path: &Path, sha1: &str) {
	if let Ok(mut r) = record().lock() {
		r.note(path, sha1);
	}
}

/// Saves the record when it has changed. A record that cannot be saved costs only the next start its time.
pub fn save() {
	let Ok(mut r) = record().lock() else { return };
	if !r.dirty {
		return;
	}
	if let Ok(text) = serde_json::to_string(&*r) {
		let file = paths::verified_file();
		let mut partial = file.clone().into_os_string();
		partial.push(".part");
		if std::fs::write(&partial, text).is_ok() && std::fs::rename(&partial, &file).is_ok() {
			r.dirty = false;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_file_is_taken_as_checked_only_while_it_is_as_it_was() {
		let dir = std::env::temp_dir().join(format!("mistinn-verified-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let file = dir.join("a.jar");
		std::fs::write(&file, b"first").unwrap();
		let mut record = Verified::default();
		assert!(!record.knows(&file, "AB12"));
		record.note(&file, "AB12");
		assert!(record.dirty);
		assert!(record.knows(&file, "ab12"));
		// another hash wanted, or a file that is not the one written down, is read again
		assert!(!record.knows(&file, "cd34"));
		assert!(!record.knows(&dir.join("b.jar"), "ab12"));
		std::fs::write(&file, b"changed since").unwrap();
		assert!(!record.knows(&file, "ab12"));
		std::fs::remove_file(&file).unwrap();
		assert!(!record.knows(&file, "ab12"));
		// what is written down reads back
		std::fs::write(&file, b"first").unwrap();
		record.note(&file, "ab12");
		let again: Verified = serde_json::from_str(&serde_json::to_string(&record).unwrap()).unwrap();
		assert!(again.knows(&file, "ab12") && !again.dirty);
		std::fs::remove_dir_all(&dir).unwrap();
	}
}

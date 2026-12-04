//! The worlds of an instance, for the window's world list and its button that continues the last one.
//!
//! The `saves` folder is the truth: every folder in it with a `level.dat` is a world. Rust Anchor Kit adds what the
//! folder cannot say, in `config/anchorkit-worlds.json`: the name the world was given, how long it has been played
//! and which one was played last. A world the kit has not seen yet (played before it came, or with it switched off)
//! shows under its folder name, as last played when its files last changed.

use crate::backup;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// The file Rust Anchor Kit keeps the worlds played in, under the instance's config folder.
const RECORD: &str = "config/anchorkit-worlds.json";

/// One world as the window shows it.
#[derive(Debug, Clone, Serialize)]
pub struct World {
	/// The world's folder under `saves`, which is how the window asks for it.
	pub folder: String,
	/// The name the world was given, or its folder's when the kit has not seen it.
	pub name: String,
	/// When it was last played, in seconds since 1970.
	pub last_played: u64,
	/// How long it has been played since the kit came, in seconds; zero when unknown.
	pub seconds: u64,
	/// How much room the world takes, in bytes.
	pub size: u64,
	/// Whether it is the world played last, which the continue button opens.
	pub last: bool,
	/// The world's own backups, newest first.
	pub backups: Vec<backup::Backup>,
}

/// What the kit writes down about one world.
#[derive(Debug, Default, Deserialize)]
struct Seen {
	#[serde(default)]
	name: String,
	#[serde(default)]
	last_played: u64,
	#[serde(default)]
	seconds: u64,
}

/// What the kit writes down about the worlds.
#[derive(Debug, Default, Deserialize)]
struct Record {
	#[serde(default)]
	last: String,
	#[serde(default)]
	worlds: BTreeMap<String, Seen>,
}

/// A world folder name the launcher may hand to the game or reach into: one plain name, nothing that climbs out of
/// `saves` or that the file system reads as something else.
pub fn safe_folder(name: &str) -> bool {
	let plain = Path::new(name).file_name().is_some_and(|n| n == std::ffi::OsStr::new(name));
	plain && !name.is_empty() && name.len() <= 255 && !name.contains(['/', '\\', ':']) && name != "." && name != ".."
}

/// The worlds of the instance in `game_dir`, the most recently played first.
pub fn list(instance: &str, game_dir: &Path) -> Vec<World> {
	let record: Record = std::fs::read_to_string(game_dir.join(RECORD))
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok())
		.unwrap_or_default();
	let mut out: Vec<World> = std::fs::read_dir(game_dir.join("saves"))
		.into_iter()
		.flatten()
		.flatten()
		.filter_map(|entry| {
			let folder = entry.file_name().to_str()?.to_string();
			let path = entry.path();
			if !safe_folder(&folder) || !path.join("level.dat").is_file() {
				return None;
			}
			let seen = record.worlds.get(&folder);
			let changed = std::fs::metadata(path.join("level.dat"))
				.and_then(|m| m.modified())
				.ok()
				.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
				.map_or(0, |d| d.as_secs());
			Some(World {
				name: seen.map(|s| s.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&folder).to_string(),
				last_played: seen.map_or(changed, |s| s.last_played.max(changed)),
				seconds: seen.map_or(0, |s| s.seconds),
				size: size_of(&path),
				last: false,
				backups: backup::list_world(instance, &folder),
				folder,
			})
		})
		.collect();
	out.sort_by_key(|w| std::cmp::Reverse(w.last_played));
	// the kit's word for the last one played wins; without it, the one whose files changed last
	let last = out
		.iter()
		.position(|w| w.folder == record.last)
		.or(if out.is_empty() { None } else { Some(0) });
	if let Some(i) = last {
		out[i].last = true;
	}
	out
}

/// Whether `folder` is a world of the instance in `game_dir`.
pub fn exists(game_dir: &Path, folder: &str) -> bool {
	safe_folder(folder) && game_dir.join("saves").join(folder).join("level.dat").is_file()
}

/// How many bytes the files under `dir` take, links not followed.
fn size_of(dir: &Path) -> u64 {
	let mut total = 0u64;
	let mut stack = vec![dir.to_path_buf()];
	while let Some(current) = stack.pop() {
		for entry in std::fs::read_dir(&current).into_iter().flatten().flatten() {
			let Ok(kind) = entry.file_type() else { continue };
			if kind.is_dir() {
				stack.push(entry.path());
			} else if kind.is_file() {
				total = total.saturating_add(entry.metadata().map_or(0, |m| m.len()));
			}
		}
	}
	total
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_plain_world_folders_are_taken() {
		assert!(safe_folder("新的世界"));
		assert!(safe_folder("World (2)"));
		for bad in ["", ".", "..", "../x", "a/b", "a\\b", "C:x"] {
			assert!(!safe_folder(bad), "{bad}");
		}
	}

	#[test]
	fn worlds_take_the_kit_s_names_and_its_last_one() {
		let dir = std::env::temp_dir().join(format!("mistinn-worlds-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		for world in ["Old", "New", "Seen"] {
			std::fs::create_dir_all(dir.join("saves").join(world)).unwrap();
			std::fs::write(dir.join("saves").join(world).join("level.dat"), b"level").unwrap();
		}
		std::fs::create_dir_all(dir.join("saves").join("not a world")).unwrap();
		std::fs::create_dir_all(dir.join("config")).unwrap();
		std::fs::write(
			dir.join(RECORD),
			r#"{"last": "Seen", "worlds": {"Seen": {"name": "看過的世界", "last_played": 4102444800, "seconds": 3600}}}"#,
		)
		.unwrap();
		let worlds = list("mistinn-worlds-test", &dir);
		assert_eq!(worlds.len(), 3);
		assert_eq!(worlds[0].folder, "Seen");
		assert_eq!(worlds[0].name, "看過的世界");
		assert_eq!(worlds[0].seconds, 3600);
		assert!(worlds[0].last);
		assert!(worlds[1..].iter().all(|w| !w.last && w.name == w.folder && w.size == 5));
		assert!(exists(&dir, "Old"));
		assert!(!exists(&dir, "not a world"));
		assert!(!exists(&dir, "../saves"));
		std::fs::remove_dir_all(&dir).unwrap();
	}
}

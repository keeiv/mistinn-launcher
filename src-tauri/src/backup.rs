//! World backups. Before each start the `saves` folder of the version being played is copied into
//! a zip in the launcher's folder under `backups/<instance>`, named by the time it was made, and only the
//! newest few are kept. Nothing is copied when no world has changed since the last backup. A backup
//! can be put back from the window: the worlds there now are backed up first, so a restore can
//! itself be undone.

use crate::paths;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many backups each version keeps.
pub const KEEP: usize = 5;

/// How much room one version's backups may take together. Past it the oldest go first, though the
/// newest always stays: a saves folder of many worlds makes backups of several gigabytes each, and
/// five of them can fill a small drive.
pub const BUDGET: u64 = 6 * 1024 * 1024 * 1024;

/// One backup as the window shows it.
#[derive(Debug, Clone, Serialize)]
pub struct Backup {
	/// The file name, which is also how the window asks for it back.
	pub name: String,
	/// When it was made, in seconds since 1970.
	pub time: u64,
	pub size: u64,
}

/// Where one instance's backups are kept.
pub fn folder(instance: &str) -> PathBuf {
	paths::backups().join(instance)
}

/// The seconds since 1970 a backup's name stands for: names are `<seconds>.zip`, nothing else.
fn time_of(name: &str) -> Option<u64> {
	let digits = name.strip_suffix(".zip")?;
	if digits.is_empty() || digits.len() > 12 || !digits.bytes().all(|b| b.is_ascii_digit()) {
		return None;
	}
	digits.parse().ok()
}

/// An instance's backups, newest first.
pub fn list(instance: &str) -> Vec<Backup> {
	list_in(&folder(instance))
}

/// The backups in a backup folder, newest first.
fn list_in(dir: &Path) -> Vec<Backup> {
	let mut out: Vec<Backup> = std::fs::read_dir(dir)
		.into_iter()
		.flatten()
		.flatten()
		.filter_map(|entry| {
			let name = entry.file_name().to_str()?.to_string();
			let time = time_of(&name)?;
			let size = entry.metadata().ok()?.len();
			Some(Backup { name, time, size })
		})
		.collect();
	out.sort_by_key(|b| std::cmp::Reverse(b.time));
	out
}

/// Every file under `dir`, with its path relative to `dir`.
fn files(dir: &Path) -> Vec<(PathBuf, PathBuf)> {
	let mut out = vec![];
	let mut stack = vec![dir.to_path_buf()];
	while let Some(current) = stack.pop() {
		for entry in std::fs::read_dir(&current).into_iter().flatten().flatten() {
			let path = entry.path();
			let Ok(kind) = entry.file_type() else { continue };
			// links are not followed: a backup holds what is in the folder, nothing it points to
			if kind.is_dir() {
				stack.push(path);
			} else if kind.is_file() {
				if let Ok(relative) = path.strip_prefix(dir) {
					out.push((path.clone(), relative.to_path_buf()));
				}
			}
		}
	}
	out
}

/// When anything under `dir` last changed, in seconds since 1970.
fn last_change(dir: &Path, list: &[(PathBuf, PathBuf)]) -> u64 {
	list.iter()
		.filter_map(|(path, _)| std::fs::metadata(path).ok()?.modified().ok())
		.chain(std::fs::metadata(dir).ok().and_then(|m| m.modified().ok()))
		.filter_map(|t| t.duration_since(UNIX_EPOCH).ok())
		.map(|d| d.as_secs())
		.max()
		.unwrap_or(0)
}

/// The seconds since 1970 now.
fn now() -> u64 {
	SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Backs up the `saves` folder of `game_dir` for `instance`, unless there is nothing to back up or
/// nothing changed since the newest backup (`force` backs up anyway). Returns the new backup.
pub fn create(instance: &str, game_dir: &Path, force: bool) -> Result<Option<Backup>> {
	create_in(&folder(instance), game_dir, force)
}

/// [`create`] into a given backup folder.
fn create_in(dir: &Path, game_dir: &Path, force: bool) -> Result<Option<Backup>> {
	create_from(dir, &game_dir.join("saves"), force)
}

/// Backs up the folder `saves` (every world, or one) into the backup folder `dir`. A forced backup is the one taken
/// before a restore, so it must hold every world file: one that cannot be read stops it, where a start would skip it.
fn create_from(dir: &Path, saves: &Path, force: bool) -> Result<Option<Backup>> {
	let saves = saves.to_path_buf();
	let list = files(&saves);
	if list.is_empty() {
		return Ok(None);
	}
	let existing = list_in(dir);
	if !force && existing.first().is_some_and(|newest| newest.time >= last_change(&saves, &list)) {
		return Ok(None);
	}
	std::fs::create_dir_all(dir)?;
	// two backups in one second (a restore right after a start) take the next free second
	let mut time = now().max(existing.first().map_or(0, |b| b.time + 1));
	while dir.join(format!("{time}.zip")).exists() {
		time += 1;
	}
	let name = format!("{time}.zip");
	let target = dir.join(&name);
	let partial = dir.join(format!("{time}.zip.part"));
	let written = write_zip(&partial, &list).with_context(|| format!("backing up {}", saves.display()));
	let skipped = match written {
		Ok(skipped) => skipped,
		Err(e) => {
			// a full disk must not leave a part file behind on every start
			let _ = std::fs::remove_file(&partial);
			return Err(e);
		}
	};
	if force && !skipped.is_empty() {
		let _ = std::fs::remove_file(&partial);
		bail!("有些存檔讀不到（{}），遊戲可能還開著。請先關掉遊戲再還原。", skipped.join("、"));
	}
	std::fs::rename(&partial, &target)?;
	prune_in(dir);
	let size = std::fs::metadata(&target).map_or(0, |m| m.len());
	Ok(Some(Backup { name, time, size }))
}

/// Writes the files into a zip, stored as they are: region files are compressed already. Returns the
/// files that could not be read, apart from the lock a running world holds.
fn write_zip(target: &Path, list: &[(PathBuf, PathBuf)]) -> Result<Vec<String>> {
	let file = std::fs::File::create(target)?;
	let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
	let options = zip::write::SimpleFileOptions::default()
		.compression_method(zip::CompressionMethod::Stored)
		.large_file(true);
	let mut buffer = vec![];
	let mut skipped = vec![];
	for (path, relative) in list {
		buffer.clear();
		let name = relative
			.iter()
			.map(|p| p.to_string_lossy().into_owned())
			.collect::<Vec<_>>()
			.join("/");
		if std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut buffer)).is_err() {
			// the game holds session.lock open while a world is loaded; it is no part of the world
			if relative.file_name().is_none_or(|n| n != "session.lock") {
				skipped.push(name);
			}
			continue;
		}
		zip.start_file(name, options)?;
		zip.write_all(&buffer)?;
	}
	zip.finish()?.flush()?;
	Ok(skipped)
}

/// Removes all but the newest [`KEEP`] backups within [`BUDGET`], and anything a stopped backup left behind.
fn prune_in(dir: &Path) {
	prune_to(dir, KEEP, BUDGET);
}

/// Keeps the newest `keep` backups, fewer when together they would take more than `budget`; the
/// newest always stays.
fn prune_to(dir: &Path, keep: usize, budget: u64) {
	let mut total: u64 = 0;
	for (i, backup) in list_in(dir).iter().enumerate() {
		total = total.saturating_add(backup.size);
		if i >= keep || (i > 0 && total > budget) {
			let _ = std::fs::remove_file(dir.join(&backup.name));
		}
	}
	for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
		if entry.file_name().to_string_lossy().ends_with(".zip.part") {
			let _ = std::fs::remove_file(entry.path());
		}
	}
}

/// Puts a backup back in place of the worlds in `game_dir`. The worlds there now are backed up
/// first; the backup is unpacked beside them, and the two folders are swapped by renaming, so the
/// worlds there now are never half deleted: if the swap fails, they stay where they were.
pub fn restore(instance: &str, game_dir: &Path, name: &str) -> Result<()> {
	restore_in(&folder(instance), game_dir, name)
}

/// [`restore`] from a given backup folder.
fn restore_in(dir: &Path, game_dir: &Path, name: &str) -> Result<()> {
	restore_into(dir, &game_dir.join("saves"), name)
}

/// Puts a backup from the backup folder `dir` back in place of the folder `saves` (every world, or one), the folder
/// there now backed up first and swapped out by renaming.
fn restore_into(dir: &Path, saves: &Path, name: &str) -> Result<()> {
	if time_of(name).is_none() {
		bail!("這不是啟動器做的備份：{name}");
	}
	let source = dir.join(name);
	if !source.is_file() {
		bail!("找不到這份備份，可能已經被較新的備份取代了。");
	}
	let saves = saves.to_path_buf();
	let mut staging = saves.clone().into_os_string();
	staging.push(".restoring");
	let staging = PathBuf::from(staging);
	let mut aside = saves.clone().into_os_string();
	aside.push(".replaced");
	let aside = PathBuf::from(aside);
	let _ = std::fs::remove_dir_all(&staging);
	if let Err(e) = unpack(&source, &staging) {
		let _ = std::fs::remove_dir_all(&staging);
		return Err(e.context(format!("unpacking {name}")));
	}
	if saves.exists() {
		if let Err(e) = create_from(dir, &saves, true) {
			let _ = std::fs::remove_dir_all(&staging);
			return Err(e.context("backing up the worlds there now"));
		}
		let _ = std::fs::remove_dir_all(&aside);
		if let Err(e) = std::fs::rename(&saves, &aside) {
			let _ = std::fs::remove_dir_all(&staging);
			bail!("現在的世界搬不動，遊戲可能還開著。請先關掉遊戲再還原。（{e}）");
		}
	}
	if let Err(e) = std::fs::rename(&staging, &saves) {
		// the worlds that were there go back, as if nothing happened
		let _ = std::fs::rename(&aside, &saves);
		let _ = std::fs::remove_dir_all(&staging);
		bail!("還原沒有完成，原本的世界已放回原處。（{e}）");
	}
	// the replaced worlds are in the backup just taken; this copy only cost the space
	let _ = std::fs::remove_dir_all(&aside);
	Ok(())
}

/// Where the backups of one world are kept: apart from the backups of every world, in a folder of their own.
fn world_folder(instance: &str, world: &str) -> PathBuf {
	folder(instance).join("worlds").join(world)
}

/// The backups of one world, newest first.
pub fn list_world(instance: &str, world: &str) -> Vec<Backup> {
	list_in(&world_folder(instance, world))
}

/// Backs up one world of `game_dir` now, whether or not it changed.
pub fn create_world(instance: &str, game_dir: &Path, world: &str) -> Result<Option<Backup>> {
	create_from(&world_folder(instance, world), &game_dir.join("saves").join(world), true)
}

/// Puts a backup of one world back in its place, the world there now backed up first; the other worlds stay as they are.
pub fn restore_world(instance: &str, game_dir: &Path, world: &str, name: &str) -> Result<()> {
	restore_into(&world_folder(instance, world), &game_dir.join("saves").join(world), name)
}

/// Unpacks a backup into `into`, refusing any entry that would land outside it.
fn unpack(zip_path: &Path, into: &Path) -> Result<()> {
	let mut archive = zip::ZipArchive::new(std::fs::File::open(zip_path)?)?;
	std::fs::create_dir_all(into)?;
	for i in 0..archive.len() {
		let mut entry = archive.by_index(i)?;
		let Some(relative) = entry.enclosed_name() else {
			bail!("the backup holds a path outside its folder");
		};
		let target = into.join(relative);
		if entry.is_dir() {
			std::fs::create_dir_all(&target)?;
			continue;
		}
		if let Some(parent) = target.parent() {
			std::fs::create_dir_all(parent)?;
		}
		let mut out = std::fs::File::create(&target)?;
		std::io::copy(&mut entry, &mut out)?;
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_plain_backup_names_are_taken() {
		assert_eq!(time_of("1764500000.zip"), Some(1_764_500_000));
		for bad in ["../1.zip", "1.zip/..", "abc.zip", ".zip", "1.zip.part", "1764500000", "1 .zip"] {
			assert_eq!(time_of(bad), None, "{bad}");
		}
	}

	#[test]
	fn a_zip_reaching_outside_is_refused() {
		let dir = std::env::temp_dir().join(format!("mistinn-backup-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		let zip_path = dir.join("evil.zip");
		{
			let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
			zip.start_file("../escaped.txt", zip::write::SimpleFileOptions::default()).unwrap();
			zip.write_all(b"x").unwrap();
			zip.finish().unwrap();
		}
		assert!(unpack(&zip_path, &dir.join("out")).is_err());
		assert!(!dir.join("escaped.txt").exists());
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// A fresh folder for one test, under the system's temp folder.
	fn scratch(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("mistinn-backup-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn backups_skip_unchanged_worlds_keep_five_and_restore() {
		let root = scratch("cycle");
		let game = root.join("game");
		let store = root.join("backups");
		let world = game.join("saves").join("World");
		std::fs::create_dir_all(&world).unwrap();
		std::fs::write(world.join("level.dat"), b"first").unwrap();

		let first = create_in(&store, &game, false).unwrap().expect("a first backup");
		// nothing changed since, so no second copy
		assert!(create_in(&store, &game, false).unwrap().is_none());
		for _ in 0..6 {
			create_in(&store, &game, true).unwrap().expect("a forced backup");
		}
		let kept = list_in(&store);
		assert_eq!(kept.len(), KEEP);
		assert!(kept.windows(2).all(|w| w[0].time > w[1].time));
		assert!(!kept.iter().any(|b| b.name == first.name), "the oldest goes first");

		std::fs::write(world.join("level.dat"), b"changed").unwrap();
		std::fs::write(world.join("new.dat"), b"new").unwrap();
		let back_to = kept.last().unwrap().name.clone();
		restore_in(&store, &game, &back_to).unwrap();
		assert_eq!(std::fs::read(world.join("level.dat")).unwrap(), b"first");
		assert!(!world.join("new.dat").exists());
		assert!(!game.join("saves.restoring").exists());
		assert!(!game.join("saves.replaced").exists());
		// the worlds that were replaced are in the newest backup now
		let newest = &list_in(&store)[0];
		let undo = root.join("undo");
		unpack(&store.join(&newest.name), &undo).unwrap();
		assert_eq!(std::fs::read(undo.join("World").join("level.dat")).unwrap(), b"changed");

		assert!(restore_in(&store, &game, "../evil.zip").is_err());
		assert!(restore_in(&store, &game, "1.zip").is_err());
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn one_world_restores_and_the_others_stay() {
		let root = scratch("one-world");
		let saves = root.join("game").join("saves");
		let (kept, other) = (saves.join("Kept"), saves.join("Other"));
		std::fs::create_dir_all(&kept).unwrap();
		std::fs::create_dir_all(&other).unwrap();
		std::fs::write(kept.join("level.dat"), b"first").unwrap();
		std::fs::write(other.join("level.dat"), b"other").unwrap();
		let store = root.join("backups").join("worlds").join("Kept");

		let first = create_from(&store, &kept, true).unwrap().expect("a backup of one world");
		std::fs::write(kept.join("level.dat"), b"changed").unwrap();
		std::fs::write(other.join("level.dat"), b"other, later").unwrap();
		restore_into(&store, &kept, &first.name).unwrap();

		assert_eq!(std::fs::read(kept.join("level.dat")).unwrap(), b"first");
		// the world beside it is left exactly as it was
		assert_eq!(std::fs::read(other.join("level.dat")).unwrap(), b"other, later");
		assert!(!saves.join("Kept.restoring").exists());
		assert!(!saves.join("Kept.replaced").exists());
		// the world as it was before the restore is the newest backup of it
		let newest = &list_in(&store)[0];
		let undo = root.join("undo");
		unpack(&store.join(&newest.name), &undo).unwrap();
		assert_eq!(std::fs::read(undo.join("level.dat")).unwrap(), b"changed");
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn backups_past_the_budget_go_oldest_first_but_the_newest_stays() {
		let dir = scratch("budget");
		for (time, size) in [(100u64, 40usize), (200, 40), (300, 40), (400, 40)] {
			std::fs::write(dir.join(format!("{time}.zip")), vec![0u8; size]).unwrap();
		}
		// room for two of them
		prune_to(&dir, KEEP, 100);
		let kept: Vec<String> = list_in(&dir).into_iter().map(|b| b.name).collect();
		assert_eq!(kept, vec!["400.zip".to_string(), "300.zip".to_string()]);
		// one larger than the whole budget still stays when it is the newest
		std::fs::write(dir.join("500.zip"), vec![0u8; 500]).unwrap();
		prune_to(&dir, KEEP, 100);
		let kept: Vec<String> = list_in(&dir).into_iter().map(|b| b.name).collect();
		assert_eq!(kept, vec!["500.zip".to_string()]);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn files_round_trip_through_a_backup() {
		let dir = std::env::temp_dir().join(format!("mistinn-backup-trip-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let world = dir.join("saves").join("World 1").join("region");
		std::fs::create_dir_all(&world).unwrap();
		std::fs::write(world.join("r.0.0.mca"), b"region").unwrap();
		std::fs::write(dir.join("saves").join("World 1").join("level.dat"), b"level").unwrap();
		let list = files(&dir.join("saves"));
		write_zip(&dir.join("b.zip"), &list).unwrap();
		unpack(&dir.join("b.zip"), &dir.join("back")).unwrap();
		assert_eq!(std::fs::read(dir.join("back/World 1/region/r.0.0.mca")).unwrap(), b"region");
		assert_eq!(std::fs::read(dir.join("back/World 1/level.dat")).unwrap(), b"level");
		let _ = std::fs::remove_dir_all(&dir);
	}
}

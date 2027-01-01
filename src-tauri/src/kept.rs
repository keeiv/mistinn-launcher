//! The backup of every world that is made before a start, world by world. Each world is packed on its own, under
//! `kept` in the backup folder, and the backup itself is a short list, `<time>.json`: every world there was at that
//! moment, and the pack each of them is in. A world nobody has played since is not packed again, the new list only
//! names the pack it is in already: packing them all took half a minute of every start once there were many.
//!
//! A list names all the worlds, never just the changed ones, so putting one back brings back every world. A pack is
//! written before the list that names it, and goes only when no list names it any more.

use crate::backup::{files, list_in, now, prune_in, unpack, write_zip, Backup};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// The folder the packed worlds are in, inside an instance's backup folder.
const PACKS: &str = "kept";
/// How much of a world's name its pack carries, so that somebody looking for it by hand finds it.
const NAME_PART: usize = 40;

/// One file of a world as it was when it was packed: the same size and the same time mean the same file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
	path: String,
	size: u64,
	/// When it was last written, in nanoseconds since 1970.
	time: u64,
}

/// One world of a backup and the pack it is in.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Packed {
	/// The world's folder; empty for files lying loose among the worlds.
	folder: String,
	pack: String,
	size: u64,
	/// Whether every file could be read. A pack with something missing is never used for a later backup.
	whole: bool,
	files: Vec<Seen>,
}

/// A backup's list: every world there was.
#[derive(Debug, Serialize, Deserialize)]
struct Moment {
	worlds: Vec<Packed>,
}

/// Whether a backup is a list of packs, and not one zip of everything.
pub fn is_list(name: &str) -> bool {
	Path::new(name).extension().is_some_and(|e| e == "json")
}

/// Whether a name is one plain file or folder name, leading nowhere else.
fn plain(name: &str) -> bool {
	let mut parts = Path::new(name).components();
	matches!((parts.next(), parts.next()), (Some(Component::Normal(only)), None) if only == name)
}

/// Reads a backup's list, refusing one that names anything outside its own folders.
fn read(dir: &Path, name: &str) -> Result<Moment> {
	let moment: Moment = serde_json::from_slice(&std::fs::read(dir.join(name))?)?;
	for world in &moment.worlds {
		let inside = |f: &Seen| Path::new(&f.path).components().all(|c| matches!(c, Component::Normal(_)));
		if !plain(&world.pack) || !(world.folder.is_empty() || plain(&world.folder)) || !world.files.iter().all(inside) {
			bail!("the backup names a place outside its folder");
		}
	}
	Ok(moment)
}

/// The packs a backup is made of and how large each is; none when its list cannot be read.
pub fn packs(dir: &Path, name: &str) -> Option<Vec<(String, u64)>> {
	let moment = read(dir, name).ok()?;
	Some(moment.worlds.into_iter().map(|w| (w.pack, w.size)).collect())
}

/// The files as they are now, in order, and whether all of them could be looked at.
fn look(list: &[(PathBuf, PathBuf)]) -> (Vec<Seen>, bool) {
	let mut all = true;
	let mut seen: Vec<Seen> = list
		.iter()
		.filter_map(|(path, relative)| {
			let found = std::fs::metadata(path).ok().and_then(|m| {
				let time = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
				Some(Seen {
					path: slashed(relative),
					size: m.len(),
					time: u64::try_from(time.as_nanos()).ok()?,
				})
			});
			all &= found.is_some();
			found
		})
		.collect();
	seen.sort_by(|a, b| a.path.cmp(&b.path));
	(seen, all)
}

/// A relative path written with forward slashes, as zips and lists keep them.
pub fn slashed(relative: &Path) -> String {
	relative
		.iter()
		.map(|p| p.to_string_lossy().into_owned())
		.collect::<Vec<_>>()
		.join("/")
}

/// The files under `saves` world by world, each with its path inside its world.
fn by_world(saves: &Path) -> BTreeMap<String, Vec<(PathBuf, PathBuf)>> {
	let mut worlds: BTreeMap<String, Vec<(PathBuf, PathBuf)>> = BTreeMap::new();
	for (path, relative) in files(saves) {
		let mut parts = relative.components();
		let first = parts.next().map(|c| c.as_os_str().to_string_lossy().into_owned());
		let inside = parts.as_path().to_path_buf();
		match first {
			Some(world) if !inside.as_os_str().is_empty() => worlds.entry(world).or_default().push((path, inside)),
			_ => worlds.entry(String::new()).or_default().push((path, relative)),
		}
	}
	worlds
}

/// Backs up every world under `saves` into the backup folder `dir`, packing only those no earlier backup holds as they
/// are now. Without `force` nothing is done when the newest backup holds them all already. A forced backup is the one
/// taken before a restore, so it must hold every world file: one that cannot be read stops it, where a start would
/// skip it.
pub fn create(dir: &Path, saves: &Path, force: bool) -> Result<Option<Backup>> {
	let worlds = by_world(saves);
	if worlds.is_empty() {
		return Ok(None);
	}
	let existing = list_in(dir);
	let earlier: Vec<Moment> = existing
		.iter()
		.filter(|b| is_list(&b.name))
		.filter_map(|b| read(dir, &b.name).ok())
		.collect();
	let store = dir.join(PACKS);
	let there = |w: &Packed| std::fs::metadata(store.join(&w.pack)).is_ok_and(|m| m.len() == w.size);

	let mut moment = Moment { worlds: vec![] };
	let mut changed = vec![];
	for (folder, list) in worlds {
		let (seen, all) = look(&list);
		let same = earlier
			.iter()
			.flat_map(|m| &m.worlds)
			.find(|w| all && w.whole && w.folder == folder && w.files == seen && there(w));
		match same {
			Some(held) => moment.worlds.push(held.clone()),
			None => changed.push((folder, list, seen, all)),
		}
	}
	if !force && changed.is_empty() && existing.first().is_some_and(|b| holds_the_same(dir, b, &moment)) {
		return Ok(None);
	}

	std::fs::create_dir_all(&store)?;
	// two backups in one second (a restore right after a start) take the next free second
	let mut time = now().max(existing.first().map_or(0, |b| b.time + 1));
	while dir.join(format!("{time}.json")).exists() || dir.join(format!("{time}.zip")).exists() {
		time += 1;
	}
	let mut made = vec![];
	let written = pack_all(&store, time, changed, force, &mut made).and_then(|packed| {
		moment.worlds.extend(packed);
		let partial = dir.join(format!("{time}.json.part"));
		std::fs::write(&partial, serde_json::to_vec(&moment)?)?;
		std::fs::rename(&partial, dir.join(format!("{time}.json")))?;
		Ok(())
	});
	if let Err(e) = written {
		// a full disk must not be left with half a backup on every start
		for pack in made {
			let _ = std::fs::remove_file(pack);
		}
		let _ = std::fs::remove_file(dir.join(format!("{time}.json.part")));
		return Err(e.context(format!("backing up {}", saves.display())));
	}
	prune_in(dir);
	Ok(Some(Backup {
		name: format!("{time}.json"),
		time,
		size: moment.worlds.iter().map(|w| w.size).sum(),
	}))
}

/// Whether a backup holds exactly these worlds, in these packs.
fn holds_the_same(dir: &Path, backup: &Backup, moment: &Moment) -> bool {
	let names = |m: &Moment| m.worlds.iter().map(|w| w.pack.clone()).collect::<HashSet<_>>();
	is_list(&backup.name) && read(dir, &backup.name).is_ok_and(|newest| names(&newest) == names(moment))
}

/// A world to pack: its folder, its files, what they looked like before, and whether all of them could be looked at.
type Changed = (String, Vec<(PathBuf, PathBuf)>, Vec<Seen>, bool);

/// Packs each of these worlds. Every file written is put in `made` first, for whoever has to clear up after a failure.
fn pack_all(store: &Path, time: u64, worlds: Vec<Changed>, force: bool, made: &mut Vec<PathBuf>) -> Result<Vec<Packed>> {
	let mut packed = vec![];
	for (i, (folder, list, files, all)) in worlds.into_iter().enumerate() {
		let part: String = folder.chars().take(NAME_PART).collect();
		let pack = format!("{time}-{i} {}.zip", part.trim_end_matches(['.', ' ']));
		let target = store.join(&pack);
		let partial = store.join(format!("{pack}.part"));
		made.push(partial.clone());
		made.push(target.clone());
		let skipped = write_zip(&partial, &list).with_context(|| format!("packing {folder}"))?;
		if force && !skipped.is_empty() {
			bail!("有些存檔讀不到（{}），遊戲可能還開著。請先關掉遊戲再還原。", skipped.join("、"));
		}
		std::fs::rename(&partial, &target)?;
		packed.push(Packed {
			folder,
			size: std::fs::metadata(&target)?.len(),
			pack,
			whole: all && skipped.is_empty(),
			files,
		});
	}
	Ok(packed)
}

/// Unpacks every world of a backup into `into`, each file with the time it had: what comes back is the same world to
/// the next backup too, which need not pack it again.
pub fn unpack_all(dir: &Path, name: &str, into: &Path) -> Result<()> {
	let moment = read(dir, name)?;
	std::fs::create_dir_all(into)?;
	for world in &moment.worlds {
		let place = if world.folder.is_empty() {
			into.to_path_buf()
		} else {
			into.join(&world.folder)
		};
		unpack(&dir.join(PACKS).join(&world.pack), &place).with_context(|| format!("unpacking {}", world.pack))?;
		for seen in &world.files {
			// a file that was skipped is not there; a time that cannot be set only costs a fresh pack later
			if let Ok(file) = std::fs::File::options().write(true).open(place.join(&seen.path)) {
				let _ = file.set_modified(UNIX_EPOCH + Duration::from_nanos(seen.time));
			}
		}
	}
	Ok(())
}

/// Removes the packs no list names any more, and anything a stopped backup left behind. While any list cannot be read
/// nothing goes: what it names is not known.
pub fn sweep(dir: &Path) {
	let mut named = HashSet::new();
	for backup in list_in(dir).iter().filter(|b| is_list(&b.name)) {
		let Some(packs) = packs(dir, &backup.name) else { return };
		named.extend(packs.into_iter().map(|(pack, _)| pack));
	}
	for entry in std::fs::read_dir(dir.join(PACKS)).into_iter().flatten().flatten() {
		if !named.contains(entry.file_name().to_string_lossy().as_ref()) {
			let _ = std::fs::remove_file(entry.path());
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A fresh folder for one test, under the system's temp folder, with a game folder and a backup folder in it.
	fn scratch(name: &str) -> (PathBuf, PathBuf, PathBuf) {
		let root = std::env::temp_dir().join(format!("mistinn-kept-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&root);
		let (saves, dir) = (root.join("game").join("saves"), root.join("backups"));
		std::fs::create_dir_all(&saves).unwrap();
		(root, saves, dir)
	}

	/// Writes one file of a world, at a time of its own, so that no two writes look alike.
	fn write(saves: &Path, path: &str, what: &[u8], time: u64) {
		let target = saves.join(path);
		std::fs::create_dir_all(target.parent().unwrap()).unwrap();
		std::fs::write(&target, what).unwrap();
		let file = std::fs::File::options().write(true).open(&target).unwrap();
		file.set_modified(UNIX_EPOCH + Duration::from_secs(time)).unwrap();
	}

	/// The packs in the store, whether or not anything names them.
	fn stored(dir: &Path) -> Vec<String> {
		let mut names: Vec<String> = std::fs::read_dir(dir.join(PACKS))
			.unwrap()
			.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
			.collect();
		names.sort();
		names
	}

	#[test]
	fn only_the_worlds_played_are_packed_again_and_all_of_them_come_back() {
		let (root, saves, dir) = scratch("played");
		write(&saves, "Played/level.dat", b"first", 1000);
		write(&saves, "Played/region/r.0.0.mca", b"land", 1000);
		write(&saves, "Left alone/level.dat", b"old", 1000);
		write(&saves, "loose.txt", b"note", 1000);
		let first = create(&dir, &saves, false).unwrap().expect("a first backup");
		assert_eq!(stored(&dir).len(), 3);
		assert!(create(&dir, &saves, false).unwrap().is_none(), "nothing changed, so nothing to do");

		write(&saves, "Played/level.dat", b"later", 2000);
		let second = create(&dir, &saves, false).unwrap().expect("a second backup");
		assert_eq!(stored(&dir).len(), 4, "one new pack, for the world that was played");
		assert_eq!(first.size, second.size, "a backup is as large as all its worlds");

		// each list names every world, the one left alone too
		for (backup, level) in [(&first, b"first"), (&second, b"later")] {
			let out = root.join(&backup.name);
			unpack_all(&dir, &backup.name, &out).unwrap();
			assert_eq!(std::fs::read(out.join("Played/level.dat")).unwrap(), level);
			assert_eq!(std::fs::read(out.join("Played/region/r.0.0.mca")).unwrap(), b"land");
			assert_eq!(std::fs::read(out.join("Left alone/level.dat")).unwrap(), b"old");
			assert_eq!(std::fs::read(out.join("loose.txt")).unwrap(), b"note");
		}
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn the_same_size_at_another_time_is_another_file() {
		let (root, saves, dir) = scratch("same-size");
		write(&saves, "World/level.dat", b"aaaaa", 1000);
		create(&dir, &saves, false).unwrap().unwrap();
		write(&saves, "World/level.dat", b"bbbbb", 1001);
		let second = create(&dir, &saves, false).unwrap().expect("the world changed");
		unpack_all(&dir, &second.name, &root.join("out")).unwrap();
		assert_eq!(std::fs::read(root.join("out/World/level.dat")).unwrap(), b"bbbbb");
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn worlds_put_back_need_no_new_pack() {
		let (root, saves, dir) = scratch("put-back");
		write(&saves, "World/level.dat", b"first", 1000);
		write(&saves, "Other/level.dat", b"other", 1000);
		let first = create(&dir, &saves, false).unwrap().unwrap();
		let before = stored(&dir);
		std::fs::remove_dir_all(&saves).unwrap();
		unpack_all(&dir, &first.name, &saves).unwrap();
		assert!(create(&dir, &saves, false).unwrap().is_none(), "the same worlds as before");
		assert_eq!(stored(&dir), before);
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn a_world_taken_away_stays_in_the_backups_from_before() {
		let (root, saves, dir) = scratch("taken-away");
		write(&saves, "Kept/level.dat", b"kept", 1000);
		write(&saves, "Gone/level.dat", b"gone", 1000);
		let first = create(&dir, &saves, false).unwrap().unwrap();
		std::fs::remove_dir_all(saves.join("Gone")).unwrap();
		let second = create(&dir, &saves, false).unwrap().expect("one world fewer is a change");
		assert_eq!(packs(&dir, &second.name).unwrap().len(), 1);
		unpack_all(&dir, &first.name, &root.join("out")).unwrap();
		assert_eq!(std::fs::read(root.join("out/Gone/level.dat")).unwrap(), b"gone");
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn a_pack_goes_only_when_no_list_names_it() {
		let (root, saves, dir) = scratch("sweep");
		write(&saves, "Left alone/level.dat", b"old", 1000);
		write(&saves, "Played/level.dat", b"0", 1000);
		for turn in 0..8u64 {
			write(&saves, "Played/level.dat", turn.to_string().as_bytes(), 2000 + turn);
			create(&dir, &saves, false).unwrap().unwrap();
		}
		let lists = list_in(&dir);
		assert_eq!(lists.len(), crate::backup::KEEP);
		// one pack for each time it was played that is still kept, and the one they all share
		assert_eq!(stored(&dir).len(), crate::backup::KEEP + 1);
		for backup in &lists {
			unpack_all(&dir, &backup.name, &root.join(&backup.name)).unwrap();
		}
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn a_pack_with_something_missing_is_not_used_again() {
		let (root, saves, dir) = scratch("not-whole");
		write(&saves, "World/level.dat", b"level", 1000);
		let first = create(&dir, &saves, false).unwrap().unwrap();
		let mut moment = read(&dir, &first.name).unwrap();
		moment.worlds[0].whole = false;
		std::fs::write(dir.join(&first.name), serde_json::to_vec(&moment).unwrap()).unwrap();
		let second = create(&dir, &saves, false).unwrap().expect("packed again");
		assert_ne!(packs(&dir, &first.name).unwrap()[0].0, packs(&dir, &second.name).unwrap()[0].0);
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn a_pack_cut_short_or_lost_is_made_again() {
		let (root, saves, dir) = scratch("cut-short");
		write(&saves, "World/level.dat", b"level", 1000);
		let first = create(&dir, &saves, false).unwrap().unwrap();
		let pack = dir.join(PACKS).join(&packs(&dir, &first.name).unwrap()[0].0);
		std::fs::write(&pack, b"short").unwrap();
		let second = create(&dir, &saves, false).unwrap().expect("packed again");
		unpack_all(&dir, &second.name, &root.join("out")).unwrap();
		assert_eq!(std::fs::read(root.join("out/World/level.dat")).unwrap(), b"level");
		assert!(unpack_all(&dir, &first.name, &root.join("none")).is_err(), "the lost one says so");
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn nothing_is_swept_while_a_list_cannot_be_read() {
		let (root, saves, dir) = scratch("unread");
		write(&saves, "World/level.dat", b"level", 1000);
		create(&dir, &saves, false).unwrap().unwrap();
		std::fs::write(dir.join(PACKS).join("1-0 Somebody's.zip"), b"x").unwrap();
		std::fs::write(dir.join("1.json"), b"{ not a list").unwrap();
		sweep(&dir);
		assert_eq!(stored(&dir).len(), 2);
		std::fs::remove_file(dir.join("1.json")).unwrap();
		sweep(&dir);
		assert_eq!(stored(&dir).len(), 1, "once it is gone, what nobody names goes");
		let _ = std::fs::remove_dir_all(&root);
	}

	#[test]
	fn a_list_reaching_outside_is_refused() {
		let (root, saves, dir) = scratch("outside");
		write(&saves, "World/level.dat", b"level", 1000);
		let first = create(&dir, &saves, false).unwrap().unwrap();
		let good = std::fs::read_to_string(dir.join(&first.name)).unwrap();
		for (from, to) in [
			("\"folder\":\"World\"", "\"folder\":\"..\""),
			("\"pack\":\"", "\"pack\":\"../"),
			("level.dat", "../level.dat"),
		] {
			assert!(good.contains(from), "{from}");
			std::fs::write(dir.join(&first.name), good.replace(from, to)).unwrap();
			assert!(unpack_all(&dir, &first.name, &root.join("out")).is_err(), "{to}");
		}
		let _ = std::fs::remove_dir_all(&root);
	}

	/// Times the backups of real worlds: `MISTINN_WORLDS` is a copy of a saves folder, and is written to.
	#[test]
	#[ignore = "needs a copy of a played saves folder"]
	fn played_worlds_take_a_moment() {
		let saves = PathBuf::from(std::env::var("MISTINN_WORLDS").expect("MISTINN_WORLDS"));
		let root = saves.with_extension("measured");
		let _ = std::fs::remove_dir_all(&root);
		let dir = root.join("backups");
		let timed = |what: &str| {
			let began = std::time::Instant::now();
			let made = create(&dir, &saves, false).unwrap();
			println!("{what}: {} ms, {made:?}, {} packs", began.elapsed().as_millis(), stored(&dir).len());
			made
		};
		timed("the first").expect("a first backup");
		assert!(timed("nothing played").is_none());
		let worlds = by_world(&saves);
		let (name, list) = worlds.iter().max_by_key(|(_, list)| list.len()).unwrap();
		let file = std::fs::File::options().append(true).open(&list[0].0).unwrap();
		file.set_modified(std::time::SystemTime::now()).unwrap();
		drop(file);
		let second = timed(&format!("the largest played ({name})")).expect("a second backup");

		let began = std::time::Instant::now();
		let out = root.join("out");
		unpack_all(&dir, &second.name, &out).unwrap();
		println!("put back: {} ms", began.elapsed().as_millis());
		let (there, back) = (files(&saves), files(&out));
		assert_eq!(there.len(), back.len());
		for (path, relative) in &there {
			assert_eq!(
				std::fs::read(path).unwrap(),
				std::fs::read(out.join(relative)).unwrap(),
				"{}",
				relative.display()
			);
		}
		assert!(
			create(&dir, &out, false).unwrap().is_none(),
			"what came back is what was there, times and all"
		);
		println!("{} files the same", there.len());
		let _ = std::fs::remove_dir_all(&root);
	}
}

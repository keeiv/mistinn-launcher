//! The 霧宿 mod itself and Rust Anchor Kit, built into the launcher binary.
//!
//! The portable exe has no resource folder beside it, so the jars live inside the binary and are
//! written out under the launcher's own folder (or straight into a mods folder) before each launch.

use anyhow::Result;
use std::path::{Path, PathBuf};

/// File name the bundled mod is written out under: its version comes from `resources/mods/mistinn.version` (see build.rs).
pub const MISTINN_JAR_NAME: &str = concat!("mistinn-", env!("MISTINN_MOD_VERSION"), ".jar");
/// The mod jar itself, compiled into the binary.
pub const MISTINN_JAR: &[u8] = include_bytes!("../resources/mods/mistinn.jar");
/// File name Rust Anchor Kit is written out under, its version from `resources/mods/anchorkit.version`. It never
/// starts with "mistinn": the frostsilver install clears those out of the mods folder.
pub const KIT_JAR_NAME: &str = concat!("anchorkit-", env!("ANCHORKIT_VERSION"), ".jar");
/// Rust Anchor Kit, the launcher's own fixes for the game: one jar for both editions, built from `kit/`.
const KIT_JAR: &[u8] = include_bytes!("../resources/mods/anchorkit.jar");

/// Writes the bundled mod into `dir` (only when missing or different), drops the jars of earlier
/// versions left there, and returns its path.
pub fn extract(dir: &Path) -> Result<PathBuf> {
	let path = write_if_changed(dir, MISTINN_JAR_NAME, MISTINN_JAR)?;
	remove_other_versions(dir, "mistinn-", MISTINN_JAR_NAME);
	Ok(path)
}

/// Writes Rust Anchor Kit into `dir` (only when missing or different), drops the kit jars of other
/// versions left there, and returns its path. `dir` is the launcher's folder of bundled jars for the
/// gilded edition, whose mods are copied from there, and the instance's mods folder for the frostsilver one.
pub fn extract_kit(dir: &Path) -> Result<PathBuf> {
	let path = write_if_changed(dir, KIT_JAR_NAME, KIT_JAR)?;
	remove_other_versions(dir, "anchorkit-", KIT_JAR_NAME);
	Ok(path)
}

/// Sets switches in Rust Anchor Kit's settings file of the instance in `game_dir`: each named line is put in, replaced
/// if it is there, and the rest of the file (the player's own switches, the notes on each) stays as it is. A file not
/// there yet is left for the kit to write, every switch on, these lines then set.
pub fn kit_switches(game_dir: &Path, switches: &[(&str, bool)]) -> Result<()> {
	let file = game_dir.join("config").join("anchorkit.properties");
	let text = std::fs::read_to_string(&file).unwrap_or_default();
	let mut lines: Vec<String> = text
		.lines()
		.filter(|line| {
			!switches
				.iter()
				.any(|(key, _)| line.split_once('=').is_some_and(|(k, _)| k.trim() == *key))
		})
		.map(String::from)
		.collect();
	lines.extend(switches.iter().map(|(key, on)| format!("{key}={on}")));
	std::fs::create_dir_all(game_dir.join("config"))?;
	std::fs::write(&file, lines.join("\n") + "\n")?;
	Ok(())
}

/// Removes every `<prefix>*.jar` in `dir` but `keep`: an update leaves no stale copy behind.
fn remove_other_versions(dir: &Path, prefix: &str, keep: &str) {
	let Ok(entries) = std::fs::read_dir(dir) else { return };
	for entry in entries.flatten() {
		let name = entry.file_name().to_string_lossy().to_string();
		let jar = Path::new(&name).extension().is_some_and(|e| e.eq_ignore_ascii_case("jar"));
		if name != keep && name.starts_with(prefix) && jar {
			let _ = std::fs::remove_file(entry.path());
		}
	}
}

/// Writes `bytes` to `dir/name` unless the file already holds exactly them, and returns its path.
fn write_if_changed(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
	std::fs::create_dir_all(dir)?;
	let path = dir.join(name);
	let same = std::fs::read(&path).is_ok_and(|existing| existing == bytes);
	if !same {
		// write beside it and rename, so a half-written jar never reaches the mods folder
		let partial = dir.join(format!("{name}.part"));
		std::fs::write(&partial, bytes)?;
		std::fs::rename(&partial, &path)?;
	}
	Ok(path)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn embedded_jar_is_a_zip() {
		assert!(MISTINN_JAR.len() > 1024);
		assert_eq!(&MISTINN_JAR[..2], b"PK");
	}

	#[test]
	fn embedded_name_carries_the_mod_version() {
		let version = env!("MISTINN_MOD_VERSION");
		assert_eq!(MISTINN_JAR_NAME, format!("mistinn-{version}.jar"));
		assert_eq!(version.split('.').count(), 3);
	}

	#[test]
	fn embedded_kit_is_a_mod_for_both_editions() {
		assert!(KIT_JAR.len() > 1024);
		assert_eq!(&KIT_JAR[..2], b"PK");
		let version = env!("ANCHORKIT_VERSION");
		assert_eq!(KIT_JAR_NAME, format!("anchorkit-{version}.jar"));
		assert!(!KIT_JAR_NAME.starts_with("mistinn"));
		// both loaders find it: Fabric by fabric.mod.json, NeoForge by its mods.toml
		let text = String::from_utf8_lossy(KIT_JAR);
		assert!(text.contains("fabric.mod.json"));
		assert!(text.contains("META-INF/neoforge.mods.toml"));
	}

	#[test]
	fn an_update_removes_earlier_versions_only() {
		let dir = std::env::temp_dir().join(format!("mistinn-bundled-versions-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		for name in [
			"mistinn-0.1.0.jar",
			"mistinn-0.1.1.jar",
			"other-mod.jar",
			"mistinn-notes.txt",
			"anchorkit-0.1.0.jar",
		] {
			std::fs::write(dir.join(name), b"x").unwrap();
		}
		remove_other_versions(&dir, "mistinn-", "mistinn-0.1.1.jar");
		assert!(!dir.join("mistinn-0.1.0.jar").exists());
		assert!(dir.join("mistinn-0.1.1.jar").exists());
		assert!(dir.join("other-mod.jar").exists());
		assert!(dir.join("mistinn-notes.txt").exists());
		assert!(dir.join("anchorkit-0.1.0.jar").exists());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn the_kit_replaces_its_own_earlier_versions_and_nothing_else() {
		let dir = std::env::temp_dir().join(format!("mistinn-bundled-kit-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		for name in ["anchorkit-0.0.1.jar", "mistinn-0.1.0.jar", "sodium.jar"] {
			std::fs::write(dir.join(name), b"x").unwrap();
		}
		let path = extract_kit(&dir).unwrap();
		assert_eq!(path, dir.join(KIT_JAR_NAME));
		assert_eq!(std::fs::read(&path).unwrap(), KIT_JAR);
		assert!(!dir.join("anchorkit-0.0.1.jar").exists());
		assert!(dir.join("mistinn-0.1.0.jar").exists());
		assert!(dir.join("sodium.jar").exists());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn writes_and_replaces_stale_copies() {
		let dir = std::env::temp_dir().join(format!("mistinn-bundled-test-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);

		let path = write_if_changed(&dir, "a.jar", b"new").unwrap();
		assert_eq!(std::fs::read(&path).unwrap(), b"new");

		std::fs::write(&path, b"old").unwrap();
		write_if_changed(&dir, "a.jar", b"new").unwrap();
		assert_eq!(std::fs::read(&path).unwrap(), b"new");
		assert!(!dir.join("a.jar.part").exists());

		std::fs::remove_dir_all(&dir).unwrap();
	}
}

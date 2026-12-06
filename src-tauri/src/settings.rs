//! The player's advanced settings: memory for the game, extra Java arguments, their own Java, and
//! whether worlds are backed up before each start. They live under `advanced` in `launcher.json`,
//! next to keys the player may have written there by hand, which are kept as they are.

use crate::paths;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The least memory the game may be given, in megabytes.
pub const MIN_MEMORY_MB: u64 = 1024;
/// How much memory is always left to the system, in megabytes.
const SYSTEM_RESERVE_MB: u64 = 1536;
/// The longest extra argument text accepted, so a stray paste cannot fill the command line.
const MAX_ARGS_LEN: usize = 2000;

/// What the player can change beyond the three ways to play.
// each switch is one checkbox of the settings form, saved under its own key
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advanced {
	/// Memory for the game in megabytes; none follows the chosen way to play.
	#[serde(default)]
	pub memory_mb: Option<u64>,
	/// Extra Java arguments, added after the launcher's own so they win.
	#[serde(default)]
	pub jvm_args: String,
	/// The player's own java executable; empty uses the runtime the launcher installs.
	#[serde(default)]
	pub java_path: String,
	/// Whether each version's worlds are backed up before the game starts.
	#[serde(default = "yes")]
	pub backups: bool,
	/// Whether the game draws less and plays quieter with its window in the background (Rust Anchor Kit).
	#[serde(default = "yes")]
	pub quiet_background: bool,
	/// Whether the notices and tutorial hints the game repeats are left out.
	#[serde(default = "yes")]
	pub quiet_prompts: bool,
	/// Whether versions without 霧宿 get the launcher's set of mods; off, only the loader goes in and the
	/// mods folder is the player's own.
	#[serde(default = "yes")]
	pub auto_mods: bool,
}

/// The default for settings that start out on.
fn yes() -> bool {
	true
}

impl Default for Advanced {
	fn default() -> Self {
		Advanced {
			memory_mb: None,
			jvm_args: String::new(),
			java_path: String::new(),
			backups: true,
			quiet_background: true,
			quiet_prompts: true,
			auto_mods: true,
		}
	}
}

/// The saved advanced settings; the defaults when there are none or they cannot be read.
pub fn load() -> Advanced {
	std::fs::read_to_string(paths::config_file())
		.ok()
		.and_then(|t| serde_json::from_str::<Value>(&t).ok())
		.and_then(|v| v.get("advanced").cloned())
		.and_then(|v| serde_json::from_value(v).ok())
		.unwrap_or_default()
}

/// Saves the advanced settings into `launcher.json`, keeping everything else in the file.
pub fn save(advanced: &Advanced) -> Result<()> {
	let path = paths::config_file();
	let text = std::fs::read_to_string(&path).unwrap_or_default();
	let merged = merge(&text, advanced)?;
	std::fs::create_dir_all(paths::root())?;
	std::fs::write(&path, merged)?;
	Ok(())
}

/// The config text with `advanced` set; other keys stay as they are. A file that is not a JSON
/// object is not overwritten, since the player may be in the middle of editing it.
fn merge(text: &str, advanced: &Advanced) -> Result<String> {
	let mut root = if text.trim().is_empty() {
		Value::Object(serde_json::Map::new())
	} else {
		serde_json::from_str::<Value>(text).map_err(|e| anyhow::anyhow!("launcher.json 不是正確的 JSON，請先修好它：{e}"))?
	};
	let Some(object) = root.as_object_mut() else {
		bail!("launcher.json 不是正確的 JSON 物件，請先修好它。");
	};
	object.insert("advanced".into(), serde_json::to_value(advanced)?);
	Ok(serde_json::to_string_pretty(&root)? + "\n")
}

/// The most memory the game may be given on a computer with `ram_mb`.
pub fn max_memory_mb(ram_mb: u64) -> u64 {
	ram_mb.saturating_sub(SYSTEM_RESERVE_MB).max(MIN_MEMORY_MB)
}

/// Checks the settings the window sends and puts them in shape: memory within what the computer
/// has (on a 256 MB step), arguments that split cleanly, and a Java that exists.
pub fn validate(mut advanced: Advanced, ram_mb: u64) -> Result<Advanced, String> {
	if let Some(mb) = advanced.memory_mb {
		let max = max_memory_mb(ram_mb);
		if !(MIN_MEMORY_MB..=max).contains(&mb) {
			return Err(format!("記憶體要在 {MIN_MEMORY_MB} 到 {max} MB 之間。"));
		}
		advanced.memory_mb = Some((mb / 256) * 256);
	}
	advanced.jvm_args = advanced.jvm_args.trim().to_string();
	if advanced.jvm_args.len() > MAX_ARGS_LEN {
		return Err(format!("Java 參數太長了（最多 {MAX_ARGS_LEN} 個字元）。"));
	}
	split_args(&advanced.jvm_args)?;
	advanced.java_path = advanced.java_path.trim().trim_matches('"').to_string();
	if !advanced.java_path.is_empty() {
		java_path(&advanced.java_path)?;
	}
	Ok(advanced)
}

/// The player's java executable, checked to be a file named java or javaw.
pub fn java_path(text: &str) -> Result<PathBuf, String> {
	let path = Path::new(text);
	let name = path.file_stem().and_then(|s| s.to_str()).map_or_default(str::to_ascii_lowercase);
	if name != "java" && name != "javaw" {
		return Err("Java 路徑要指到 java.exe 或 javaw.exe。".into());
	}
	if !path.is_file() {
		return Err(format!("找不到 {text}。"));
	}
	Ok(path.to_path_buf())
}

/// Splits argument text at spaces; double quotes keep spaces inside one argument.
pub fn split_args(text: &str) -> Result<Vec<String>, String> {
	let mut out = vec![];
	let mut current = String::new();
	let mut quoted = false;
	let mut started = false;
	for c in text.chars() {
		match c {
			'"' => {
				quoted = !quoted;
				started = true;
			}
			c if c.is_whitespace() && !quoted => {
				if started {
					out.push(std::mem::take(&mut current));
					started = false;
				}
			}
			c => {
				current.push(c);
				started = true;
			}
		}
	}
	if quoted {
		return Err("Java 參數裡的引號沒有成對。".into());
	}
	if started {
		out.push(current);
	}
	if let Some(bad) = out.iter().find(|a| !a.starts_with('-')) {
		return Err(format!("每個 Java 參數都要以 - 開頭（{bad}）。"));
	}
	Ok(out)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn settings_saved_before_a_switch_existed_have_it_on() {
		let old: Advanced = serde_json::from_str(r#"{ "jvm_args": "", "java_path": "" }"#).unwrap();
		assert!(old.auto_mods && old.backups && old.quiet_prompts);
		let off: Advanced = serde_json::from_str(r#"{ "auto_mods": false }"#).unwrap();
		assert!(!off.auto_mods);
	}

	#[test]
	fn saving_keeps_the_other_keys() {
		let text = r#"{ "msa_client_id": "abc", "other": [1, 2] }"#;
		let advanced = Advanced {
			memory_mb: Some(4096),
			..Advanced::default()
		};
		let merged: Value = serde_json::from_str(&merge(text, &advanced).unwrap()).unwrap();
		assert_eq!(merged["msa_client_id"], "abc");
		assert_eq!(merged["other"][1], 2);
		assert_eq!(merged["advanced"]["memory_mb"], 4096);
		assert_eq!(merged["advanced"]["backups"], true);
	}

	#[test]
	fn a_broken_file_is_not_overwritten() {
		assert!(merge("{ not json", &Advanced::default()).is_err());
		assert!(merge("[1]", &Advanced::default()).is_err());
		assert!(merge("", &Advanced::default()).is_ok());
	}

	#[test]
	fn missing_fields_take_their_defaults() {
		let a: Advanced = serde_json::from_str("{}").unwrap();
		assert_eq!(a, Advanced::default());
	}

	#[test]
	fn arguments_split_at_spaces_outside_quotes() {
		assert_eq!(
			split_args(r#" -XX:+UseZGC  "-Dsome.path=C:\My Files" -Da="#).unwrap(),
			vec!["-XX:+UseZGC", r"-Dsome.path=C:\My Files", "-Da="]
		);
		assert_eq!(split_args("").unwrap(), Vec::<String>::new());
		assert!(split_args(r#"-Da="b"#).is_err());
		assert!(split_args("-Da notAnOption").is_err());
	}

	#[test]
	fn memory_stays_within_the_computer() {
		let ok = validate(
			Advanced {
				memory_mb: Some(4100),
				..Advanced::default()
			},
			16384,
		)
		.unwrap();
		assert_eq!(ok.memory_mb, Some(4096));
		for mb in [512, 16000] {
			let too = Advanced {
				memory_mb: Some(mb),
				..Advanced::default()
			};
			assert!(validate(too, 16384).is_err());
		}
		assert_eq!(max_memory_mb(2048), MIN_MEMORY_MB);
	}

	#[test]
	fn java_must_be_named_java() {
		assert!(java_path(r"C:\Windows\notepad.exe").is_err());
	}
}

//! How long each version has been played and when it was last started, kept in
//! `playtime.json` in the launcher's folder, by instance.

use crate::paths;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One instance's time in the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    /// Seconds in the game, all starts together.
    #[serde(default)]
    pub seconds: u64,
    /// When the game was last started, in seconds since 1970; zero for never.
    #[serde(default)]
    pub last_played: u64,
}

/// The file the times are kept in.
fn file() -> PathBuf {
    paths::playtime_file()
}

/// Every instance's time; empty when the file is missing or cannot be read.
fn load() -> BTreeMap<String, Played> {
    std::fs::read_to_string(file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Changes one instance's time and saves the file; a failure to save only loses the count.
fn update(instance: &str, change: impl FnOnce(&mut Played)) {
    let mut all = load();
    change(all.entry(instance.to_string()).or_default());
    if let Ok(text) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::create_dir_all(paths::root());
        let _ = std::fs::write(file(), text + "\n");
    }
}

/// One instance's time in the game.
pub fn get(instance: &str) -> Played {
    load().get(instance).copied().unwrap_or_default()
}

/// Notes that the game has just been started, at `now` (seconds since 1970).
pub fn started(instance: &str, now: u64) {
    update(instance, |p| p.last_played = now);
}

/// Adds the length of a game that has just ended.
pub fn add(instance: &str, seconds: u64) {
    update(instance, |p| p.seconds = p.seconds.saturating_add(seconds));
}

//! Fabric Loader: which game versions it supports, and the launch profile that adds the loader's
//! libraries and main class on top of vanilla.

use crate::net::{self, Download};
use crate::paths;
use anyhow::{anyhow, Context, Result};

/// Fabric's metadata service.
const META: &str = "https://meta.fabricmc.net/v2";
/// What the player is told when Fabric cannot be asked and nothing is left from an earlier start.
const UNANSWERED: &str = "模組載入器（Fabric）的伺服器沒有回應，遊戲先不打開，免得世界少了模組。請檢查網路，過一會兒再試一次";

/// Whether Fabric supports this game version at all.
async fn supports(meta: &str, game_version: &str) -> Result<bool> {
	let versions = net::remembered(&format!("{meta}/versions/game")).await?;
	Ok(versions
		.as_array()
		.is_some_and(|list| list.iter().any(|v| v.get("version").and_then(|s| s.as_str()) == Some(game_version))))
}

/// The newest stable loader for the game version.
async fn latest_loader(meta: &str, game_version: &str) -> Result<String> {
	let loaders = net::remembered(&format!("{meta}/versions/loader/{game_version}")).await?;
	let list = loaders.as_array().ok_or_else(|| anyhow!("no Fabric loader for {game_version}"))?;
	let pick = list
		.iter()
		.find(|l| l.pointer("/loader/stable").and_then(serde_json::Value::as_bool).unwrap_or(false))
		.or_else(|| list.first())
		.ok_or_else(|| anyhow!("no Fabric loader for {game_version}"))?;
	Ok(pick
		.pointer("/loader/version")
		.and_then(|v| v.as_str())
		.unwrap_or_default()
		.to_string())
}

/// The launch profile of the newest stable loader for a game version; none when Fabric does not support it.
pub async fn find(game_version: &str) -> Result<Option<Profile>> {
	find_at(META, game_version).await
}

/// [`find`], asking the service at `meta`. No answer is not a no: a game started without its loader opens the player's
/// worlds with none of their mods, and everything of the mods' in them is lost.
async fn find_at(meta: &str, game_version: &str) -> Result<Option<Profile>> {
	let (supported, loader) = tokio::join!(supports(meta, game_version), latest_loader(meta, game_version));
	if !supported.context(UNANSWERED)? {
		return Ok(None);
	}
	Ok(Some(
		profile(meta, game_version, &loader.context(UNANSWERED)?)
			.await
			.context(UNANSWERED)?,
	))
}

/// What Fabric adds to a game version: its main class, its libraries and its extra arguments.
pub struct Profile {
	pub main_class: String,
	pub libraries: Vec<Download>,
	pub jvm_args: Vec<String>,
	pub game_args: Vec<String>,
}

/// Fabric's launch profile for a game version and loader version.
async fn profile(meta: &str, game_version: &str, loader: &str) -> Result<Profile> {
	let json = net::remembered(&format!("{meta}/versions/loader/{game_version}/{loader}/profile/json")).await?;
	let mut libraries = vec![];
	for lib in json.get("libraries").and_then(|l| l.as_array()).into_iter().flatten() {
		let Some(name) = lib.get("name").and_then(|n| n.as_str()) else {
			continue;
		};
		let Some(relative) = paths::maven_path(name) else { continue };
		let base = lib.get("url").and_then(|u| u.as_str()).unwrap_or("https://maven.fabricmc.net/");
		let base = if base.ends_with('/') {
			base.to_string()
		} else {
			format!("{base}/")
		};
		libraries.push(Download {
			url: format!("{base}{}", relative.to_string_lossy().replace('\\', "/")),
			path: paths::libraries().join(&relative),
			sha1: lib.get("sha1").and_then(|s| s.as_str()).map(String::from),
		});
	}
	let strings = |pointer: &str| -> Vec<String> {
		json.pointer(pointer)
			.and_then(|a| a.as_array())
			.map_or_default(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
	};
	Ok(Profile {
		main_class: json.get("mainClass").and_then(|m| m.as_str()).unwrap_or_default().to_string(),
		libraries,
		jvm_args: strings("/arguments/jvm"),
		game_args: strings("/arguments/game"),
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Nobody answering is a failed start, never a version without Fabric.
	#[tokio::test]
	async fn no_answer_is_not_a_no() {
		assert!(find_at("http://127.0.0.1:9/v2", "26.3").await.is_err());
	}
}

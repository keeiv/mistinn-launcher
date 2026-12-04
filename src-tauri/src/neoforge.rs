//! `NeoForge`, for 霧宿：追放-霜銀 (the frostsilver edition): installed once with `NeoForge`'s own
//! installer, which patches the game the way `NeoForge` needs; then launched from the version
//! description the installer leaves, the libraries it names fetched (and checked) like any other.
//! The frostsilver mod itself comes from the edition's GitHub release of the same version as the
//! gilded mod built into this launcher, so the two editions can always play together.

use crate::fabric::Profile;
use crate::launch::Edition;
use crate::net::{self, Download};
use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The `NeoForge` release the frostsilver edition is built against.
pub const VERSION: &str = "26.3.0.118";
/// `NeoForge`'s maven, where its installer lives.
const MAVEN: &str = "https://maven.neoforged.net/releases";
/// Where the frostsilver mod's releases are published.
const RELEASES: &str = "https://github.com/keeiv/mistinn-exile-neoforge/releases/download";

/// The version id the installer writes.
fn version_id() -> String {
	format!("neoforge-{VERSION}")
}

/// The installer's version description, once installed.
fn version_file() -> PathBuf {
	paths::versions().join(version_id()).join(format!("{}.json", version_id()))
}

/// The patched game the installer makes; `NeoForge` cannot start without it.
fn patched_client() -> PathBuf {
	paths::libraries()
		.join("net/neoforged/minecraft-client-patched")
		.join(VERSION)
		.join(format!("minecraft-client-patched-{VERSION}.jar"))
}

/// Whether `NeoForge` is installed and whole.
pub fn installed() -> bool {
	version_file().exists() && patched_client().exists()
}

/// Installs `NeoForge` into the launcher's folder unless it is already there, with `java` running the
/// installer headless. `log` receives the installer's last lines if it fails.
pub async fn ensure(java: &Path, log: impl Fn(String)) -> Result<()> {
	if installed() {
		return Ok(());
	}
	let root = paths::root();
	std::fs::create_dir_all(&root)?;
	// the installer only installs where a launcher keeps its profiles
	let profiles = root.join("launcher_profiles.json");
	if !profiles.exists() {
		std::fs::write(&profiles, "{\"profiles\":{}}")?;
	}
	let installer = root.join("installers").join(format!("neoforge-{VERSION}-installer.jar"));
	net::fetch_all(
		vec![Download {
			url: format!("{MAVEN}/net/neoforged/neoforge/{VERSION}/neoforge-{VERSION}-installer.jar"),
			path: installer.clone(),
			sha1: None,
		}],
		|_, _| {},
	)
	.await?;
	let output = tokio::process::Command::new(java)
		.arg("-jar")
		.arg(&installer)
		.arg("--install-client")
		.arg(&root)
		.current_dir(installer.parent().unwrap_or(&root))
		.output()
		.await
		.with_context(|| format!("starting the NeoForge installer with {}", java.display()))?;
	if !output.status.success() || !installed() {
		let text = String::from_utf8_lossy(&output.stdout);
		for line in text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev() {
			log(format!("[neoforge installer] {line}"));
		}
		bail!("the NeoForge installer did not finish ({})", output.status);
	}
	Ok(())
}

/// What `NeoForge` adds to the game: its main class, its libraries and its arguments, read from the
/// installed version description.
pub fn profile() -> Result<Profile> {
	let text = std::fs::read_to_string(version_file()).with_context(|| format!("reading {}", version_file().display()))?;
	let json: Value = serde_json::from_str(&text)?;
	let mut libraries = vec![];
	for lib in json.get("libraries").and_then(|l| l.as_array()).into_iter().flatten() {
		let artifact = lib.pointer("/downloads/artifact");
		let path = artifact
			.and_then(|a| a.get("path"))
			.and_then(|p| p.as_str())
			.map(PathBuf::from)
			.or_else(|| lib.get("name").and_then(|n| n.as_str()).and_then(paths::maven_path));
		let Some(relative) = path else { continue };
		let url = artifact.and_then(|a| a.get("url")).and_then(|u| u.as_str()).unwrap_or_default();
		if url.is_empty() {
			continue;
		}
		libraries.push(Download {
			url: url.to_string(),
			path: paths::libraries().join(relative),
			sha1: artifact.and_then(|a| a.get("sha1")).and_then(|s| s.as_str()).map(String::from),
		});
	}
	let strings = |pointer: &str| -> Vec<String> {
		json.pointer(pointer)
			.and_then(|a| a.as_array())
			.map_or_default(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
	};
	let main_class = json
		.get("mainClass")
		.and_then(|m| m.as_str())
		.ok_or_else(|| anyhow!("the NeoForge version description names no main class"))?
		.to_string();
	Ok(Profile {
		main_class,
		libraries,
		jvm_args: strings("/arguments/jvm"),
		game_args: strings("/arguments/game"),
	})
}

/// The frostsilver mod of a version in `cache`: moved there from the fetched releases when one of
/// that version was fetched already (a launcher built after the release it once fetched), else
/// downloaded from its GitHub release. Jars of other versions left in `cache` go.
pub async fn mod_jar(version: &str, cache: &Path) -> Result<PathBuf> {
	let name = crate::modupdate::jar_name(Edition::Frostsilver, version);
	let path = cache.join(&name);
	if !path.exists() {
		if let Some(fetched) = crate::modupdate::fetched(Edition::Frostsilver, version) {
			std::fs::create_dir_all(cache)?;
			if std::fs::rename(&fetched, &path).is_err() {
				std::fs::copy(&fetched, &path)?;
				let _ = std::fs::remove_file(&fetched);
			}
		}
	}
	for entry in std::fs::read_dir(cache).into_iter().flatten().flatten() {
		let other = entry.file_name().to_string_lossy().to_string();
		let jar = Path::new(&other).extension().is_some_and(|e| e.eq_ignore_ascii_case("jar"));
		if other != name && other.starts_with("mistinn-neoforge-") && jar {
			let _ = std::fs::remove_file(entry.path());
		}
	}
	net::fetch_all(
		vec![Download {
			url: format!("{RELEASES}/v{version}/{name}"),
			path: path.clone(),
			sha1: None,
		}],
		|_, _| {},
	)
	.await
	.with_context(|| format!("downloading 霧宿：追放-霜銀 {version}"))?;
	Ok(path)
}

/// Puts the frostsilver mod alone in an instance's mods folder: any other 霧宿 jar there goes.
pub fn install_mod(jar: &Path, game_dir: &Path) -> Result<()> {
	let mods = game_dir.join("mods");
	std::fs::create_dir_all(&mods)?;
	for entry in std::fs::read_dir(&mods)? {
		let path = entry?.path();
		let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
		let is_jar = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jar"));
		if name.starts_with("mistinn") && is_jar && Some(name.as_str()) != jar.file_name().and_then(|n| n.to_str()) {
			std::fs::remove_file(&path)?;
		}
	}
	std::fs::copy(jar, mods.join(jar.file_name().unwrap_or_default()))?;
	Ok(())
}

/// Turns off `NeoForge`'s early loading window, the extra window it draws while the game loads: one
/// less thing on the graphics card at start, the game's own loading screen showing instead. Kept in
/// the instance's `config/fml.toml`, which `NeoForge` reads and keeps the setting of.
pub fn no_early_window(game_dir: &Path) -> Result<()> {
	let config = game_dir.join("config");
	std::fs::create_dir_all(&config)?;
	let file = config.join("fml.toml");
	let text = std::fs::read_to_string(&file).unwrap_or_default();
	let mut lines: Vec<String> = text
		.lines()
		.filter(|line| !line.trim_start().starts_with("earlyWindowControl"))
		.map(String::from)
		.collect();
	lines.push("earlyWindowControl = false".to_string());
	std::fs::write(&file, lines.join("\n") + "\n")?;
	Ok(())
}

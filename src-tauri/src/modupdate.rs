//! Newer builds of the 霧宿 mod than the one this launcher carries. When the gilded or the
//! frostsilver repository publishes a release with a newer jar, the launcher fetches it, checks it
//! against the SHA-256 GitHub records for it, and plays it instead of its own copy, so a new mod
//! version reaches players before a new launcher does. 霧宿：森語 (woodland) comes from its releases only: no copy
//! of it is built in.
//!
//! A jar is only taken when it still plays on the Minecraft version this launcher installs (and,
//! for the frostsilver edition, on the `NeoForge` build it installs): a release made for a later
//! game version waits for a launcher that can run it. Every failure is quiet and leaves the
//! launcher on the newest jar it already has, its own copy at the least.

use crate::launch::{Edition, MISTINN_VERSION};
use crate::{bundled, neoforge, net, patch, paths};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// The mod version built into this launcher.
pub const BUILT_IN: &str = env!("MISTINN_MOD_VERSION");
/// What a version must be newer than to be fetched and played: the built-in one, or any at all for 森語, which has none.
fn floor(edition: Edition) -> &'static str {
	match edition {
		Edition::Gilded | Edition::Frostsilver => BUILT_IN,
		Edition::Woodland => "0.0.0",
	}
}

/// How long the question to GitHub may take before it is given up quietly.
const CHECK_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// The largest jar accepted, in bytes: far above a real build, far below a runaway download.
const MAX_SIZE: u64 = 256 * 1024 * 1024;

/// Where an edition's releases are published.
fn repo(edition: Edition) -> &'static str {
	match edition {
		Edition::Gilded => "keeiv/mistinn-exile",
		Edition::Frostsilver => "keeiv/mistinn-exile-neoforge",
		Edition::Woodland => "keeiv/mistinn-woodland",
	}
}

/// The file name an edition's jar of `version` is published and kept under.
pub fn jar_name(edition: Edition, version: &str) -> String {
	match edition {
		Edition::Gilded => format!("mistinn-{version}.jar"),
		Edition::Frostsilver => format!("mistinn-neoforge-{version}.jar"),
		Edition::Woodland => format!("woodland-{version}.jar"),
	}
}

/// Where fetched jars are kept, one folder per edition.
fn dir(edition: Edition) -> PathBuf {
	let name = match edition {
		Edition::Gilded => "gilded",
		Edition::Frostsilver => "frostsilver",
		Edition::Woodland => "woodland",
	};
	paths::root().join("mod-updates").join(name)
}

/// A plain x.y.z version as numbers.
fn parse(version: &str) -> Option<[u32; 3]> {
	let parts: Vec<&str> = version.split('.').collect();
	if parts.len() != 3
		|| !parts
			.iter()
			.all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
	{
		return None;
	}
	Some([parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?])
}

/// Whether `version` is newer than `than`; anything that is not x.y.z is never newer.
fn newer(version: &str, than: &str) -> bool {
	matches!((parse(version), parse(than)), (Some(a), Some(b)) if a > b)
}

/// A fetched jar this launcher can play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
	pub version: String,
	pub path: PathBuf,
}

/// The newest jar of `edition` already fetched that is newer than the built-in one, if any.
pub fn cached(edition: Edition) -> Option<Fetched> {
	newest_in(&dir(edition), edition)
}

/// The newest jar of `edition` in `dir` that is newer than the built-in one.
fn newest_in(dir: &Path, edition: Edition) -> Option<Fetched> {
	let prefix = jar_name(edition, "");
	let prefix = prefix.trim_end_matches(".jar");
	std::fs::read_dir(dir)
		.ok()?
		.flatten()
		.filter_map(|entry| {
			let name = entry.file_name().to_string_lossy().to_string();
			let version = name.strip_prefix(prefix)?.strip_suffix(".jar")?.to_string();
			// the gilded prefix also matches the frostsilver names, which carry a word, not a number
			parse(&version)?;
			newer(&version, floor(edition)).then(|| Fetched {
				version,
				path: entry.path(),
			})
		})
		.max_by_key(|f| parse(&f.version))
}

/// The mod version `edition` plays now: the newest fetched one, or the built-in one (0.0.0 for a 森語 not fetched yet).
pub fn version(edition: Edition) -> String {
	cached(edition).map_or_else(|| floor(edition).to_string(), |f| f.version)
}

/// A release as GitHub's API describes it, as far as this module reads it.
#[derive(Debug, Deserialize)]
pub struct Release {
	tag_name: String,
	#[serde(default)]
	draft: bool,
	#[serde(default)]
	prerelease: bool,
	#[serde(default)]
	assets: Vec<ReleaseAsset>,
}

/// One file of a release as GitHub's API describes it.
#[derive(Debug, Deserialize)]
struct ReleaseAsset {
	name: String,
	browser_download_url: String,
	#[serde(default)]
	digest: Option<String>,
	size: u64,
}

/// A newer jar a release offers, ready to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
	pub version: String,
	pub name: String,
	pub url: String,
	pub sha256: String,
	pub size: u64,
}

/// What `release` offers over `have`: nothing unless it is a published release of the expected tag
/// form, newer than `have`, carrying exactly the expected jar at the expected address with a
/// SHA-256 digest.
pub fn offer(release: &Release, edition: Edition, have: &str) -> Option<Offer> {
	if release.draft || release.prerelease {
		return None;
	}
	let version = release.tag_name.strip_prefix('v')?;
	if !newer(version, have) {
		return None;
	}
	let name = jar_name(edition, version);
	let found = release.assets.iter().find(|a| a.name == name)?;
	let url = format!("https://github.com/{}/releases/download/v{version}/{name}", repo(edition));
	if found.browser_download_url != url || found.size == 0 || found.size > MAX_SIZE {
		return None;
	}
	let sha256 = found.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
	if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
		return None;
	}
	Some(Offer {
		version: version.to_string(),
		name,
		url,
		sha256,
		size: found.size,
	})
}

/// Reads one text file out of a jar.
fn read_entry(jar: &[u8], entry: &str) -> Option<String> {
	let mut archive = zip::ZipArchive::new(std::io::Cursor::new(jar)).ok()?;
	let mut text = String::new();
	archive.by_name(entry).ok()?.read_to_string(&mut text).ok()?;
	Some(text)
}

/// The next minor game version after `version`: 26.3 gives 26.4.
fn next_minor(version: &str) -> Option<String> {
	let (major, minor) = version.split_once('.')?;
	let minor: u32 = minor.split('.').next()?.parse().ok()?;
	Some(format!("{major}.{}", minor + 1))
}

/// Whether a dotted `NeoForge` version `low` is no later than `have`, number by number.
fn not_after(low: &str, have: &str) -> bool {
	let numbers = |v: &str| -> Option<Vec<u32>> { v.split('.').map(|p| p.parse().ok()).collect() };
	let (Some(mut low), Some(mut have)) = (numbers(low), numbers(have)) else {
		return false;
	};
	let len = low.len().max(have.len());
	low.resize(len, 0);
	have.resize(len, 0);
	low <= have
}

/// The `versionRange` of the dependency on `id` in a `neoforge.mods.toml`.
fn range_of<'a>(toml: &'a str, id: &str) -> Option<&'a str> {
	let block = toml.split("[[dependencies.").find(|b| b.contains(&format!("modId = \"{id}\"")))?;
	let line = block.lines().find(|l| l.trim_start().starts_with("versionRange"))?;
	let value = line.split_once('=')?.1.trim();
	value.strip_prefix('"')?.strip_suffix('"')
}

/// Why `jar` cannot be played as `edition`'s `version` by this launcher, or `None` when it can: it
/// must name itself as that version and ask for this launcher's game version.
pub fn unplayable(jar: &[u8], edition: Edition, version: &str) -> Option<String> {
	match edition {
		Edition::Gilded | Edition::Woodland => {
			let (id, name) = if edition == Edition::Woodland {
				("woodland", "霧宿：森語")
			} else {
				("mistinn", "霧宿")
			};
			let Some(text) = read_entry(jar, "fabric.mod.json") else {
				return Some("no fabric.mod.json".into());
			};
			let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
				return Some("fabric.mod.json does not parse".into());
			};
			if json["id"] != id || json["version"] != version {
				return Some(format!("not {name} {version}"));
			}
			let wants = json["depends"]["minecraft"].as_str().unwrap_or_default();
			if wants != format!("~{MISTINN_VERSION}") && wants != MISTINN_VERSION {
				return Some(format!("made for Minecraft {wants}, this launcher plays {MISTINN_VERSION}"));
			}
			None
		}
		Edition::Frostsilver => {
			let Some(toml) = read_entry(jar, "META-INF/neoforge.mods.toml") else {
				return Some("no neoforge.mods.toml".into());
			};
			if !toml.lines().any(|l| l.trim() == format!("version = \"{version}\"")) {
				return Some(format!("not 霧宿 {version}"));
			}
			let game = format!("[{MISTINN_VERSION},{})", next_minor(MISTINN_VERSION).unwrap_or_default());
			let wants = range_of(&toml, "minecraft").unwrap_or_default();
			if wants != game {
				return Some(format!("made for Minecraft {wants}, this launcher plays {game}"));
			}
			let loader = range_of(&toml, "neoforge").unwrap_or_default();
			let low = loader.strip_prefix('[').and_then(|r| r.split(',').next()).unwrap_or_default();
			if !not_after(low, neoforge::VERSION) {
				return Some(format!("needs NeoForge {loader}, this launcher installs {}", neoforge::VERSION));
			}
			None
		}
	}
}

/// Asks GitHub for `edition`'s latest release and fetches its jar when it is newer than the one
/// in use and playable here; returns what `edition` should play afterwards. Old fetched jars are
/// dropped once a newer one is in place, and so are those the built-in jar has caught up with. A
/// jar turned away once (its digest or its contents) is not fetched again: the next release, or the
/// same one uploaded anew, is. `log` hears what happened.
pub async fn refresh(edition: Edition, log: impl Fn(String)) -> Option<Fetched> {
	// the check at start and the one before a launch may overlap: one writes, the other waits
	static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
	let _turn = ONE_AT_A_TIME.lock().await;
	let folder = dir(edition);
	drop_caught_up(&folder, edition);
	let have = version(edition);
	if let Some(offered) = latest(edition).await.and_then(|r| offer(&r, edition, &have)) {
		if turned_away(&folder, &offered) {
			return cached(edition);
		}
		match fetch(&offered, edition, &log).await {
			Ok(path) => {
				log(format!("[launcher] {} fetched from its release", offered.name));
				drop_older(&folder, edition, &path);
			}
			Err(Failure::Refused(e)) => {
				log(format!("[launcher] {} not taken, and not fetched again: {e:#}", offered.name));
				turn_away(&folder, &offered);
			}
			Err(Failure::Unreached(e)) => log(format!("[launcher] {} not taken: {e:#}", offered.name)),
		}
	}
	cached(edition)
}

/// The fetched jar of exactly `version`, if one is kept: the frostsilver edition plays its built-in
/// version from here rather than downloading it again.
pub fn fetched(edition: Edition, version: &str) -> Option<PathBuf> {
	let path = dir(edition).join(jar_name(edition, version));
	path.is_file().then_some(path)
}

/// The file that lists the jars turned away, one `<version> <sha256>` a line.
const TURNED_AWAY: &str = "turned-away.txt";

/// Whether this very jar was turned away before.
fn turned_away(dir: &Path, offered: &Offer) -> bool {
	let line = format!("{} {}", offered.version, offered.sha256);
	std::fs::read_to_string(dir.join(TURNED_AWAY)).is_ok_and(|text| text.lines().any(|l| l.trim() == line))
}

/// Notes that this jar was turned away, so it is not downloaded again at every start.
fn turn_away(dir: &Path, offered: &Offer) {
	let mut text = std::fs::read_to_string(dir.join(TURNED_AWAY)).unwrap_or_default();
	let _ = writeln!(text, "{} {}", offered.version, offered.sha256);
	let _ = std::fs::create_dir_all(dir);
	let _ = std::fs::write(dir.join(TURNED_AWAY), text);
}

/// Removes fetched jars the built-in one has caught up with: every older one, and for the gilded
/// edition the one of the built-in version too, whose copy is inside the launcher. The frostsilver
/// one of the built-in version stays until a start takes it (see [`fetched`]).
fn drop_caught_up(dir: &Path, edition: Edition) {
	let prefix = jar_name(edition, "");
	let prefix = prefix.trim_end_matches(".jar");
	let Ok(entries) = std::fs::read_dir(dir) else { return };
	for entry in entries.flatten() {
		let name = entry.file_name().to_string_lossy().to_string();
		let Some(version) = name.strip_prefix(prefix).and_then(|n| n.strip_suffix(".jar")) else {
			continue;
		};
		if parse(version).is_none() || newer(version, floor(edition)) {
			continue;
		}
		if version != BUILT_IN || edition == Edition::Gilded {
			let _ = std::fs::remove_file(entry.path());
		}
	}
}

/// The latest release of `edition`, or `None` on any failure.
async fn latest(edition: Edition) -> Option<Release> {
	let url = format!("https://api.github.com/repos/{}/releases/latest", repo(edition));
	let response = net::client()
		.get(&url)
		.header("Accept", "application/vnd.github+json")
		.timeout(CHECK_TIMEOUT)
		.send()
		.await
		.ok()?;
	if !response.status().is_success() {
		return None;
	}
	response.json().await.ok()
}

/// Why a fetch came to nothing.
enum Failure {
	/// The jar arrived and was not right: another try would bring the same jar.
	Refused(anyhow::Error),
	/// The jar could not be fetched or kept; another try may work.
	Unreached(anyhow::Error),
}

/// Downloads an offered jar, keeps it only when its SHA-256 matches and it plays here, and returns
/// where it is.
async fn fetch(offered: &Offer, edition: Edition, log: &impl Fn(String)) -> std::result::Result<PathBuf, Failure> {
	let bytes = match remake(offered, edition, log).await {
		Some(bytes) => bytes,
		None => download(offered).await.map_err(Failure::Unreached)?,
	};
	if bytes.len() as u64 > MAX_SIZE {
		return Err(Failure::Refused(anyhow::anyhow!("{} is larger than any real build", offered.name)));
	}
	let got = hex::encode(Sha256::digest(&bytes));
	if got != offered.sha256 {
		return Err(Failure::Refused(anyhow::anyhow!(
			"{} does not match its recorded SHA-256",
			offered.name
		)));
	}
	if let Some(why) = unplayable(&bytes, edition, &offered.version) {
		return Err(Failure::Refused(anyhow::anyhow!("{}: {why}", offered.name)));
	}
	keep(&dir(edition), &offered.name, &bytes).map_err(Failure::Unreached)
}

/// The bytes of an offered jar made out of the one played now, with only what changed fetched; none when there is none
/// to start from, when it cannot be done, and when what comes out is not the very jar that was offered.
async fn remake(offered: &Offer, edition: Edition, log: &impl Fn(String)) -> Option<Vec<u8>> {
	let old = match cached(edition) {
		Some(have) => std::fs::read(have.path).ok()?,
		None if edition == Edition::Gilded => bundled::MISTINN_JAR.to_vec(),
		None => return None,
	};
	match patch::make(&offered.url, offered.size, &old).await {
		Ok((bytes, fetched)) if hex::encode(Sha256::digest(&bytes)) == offered.sha256 => {
			log(format!("[launcher] {}: {fetched} bytes fetched of {}", offered.name, offered.size));
			Some(bytes)
		}
		Ok(_) => {
			log(format!(
				"[launcher] {} could not be made from the last one, fetching all of it",
				offered.name
			));
			None
		}
		Err(e) => {
			log(format!("[launcher] {} is fetched whole: {e:#}", offered.name));
			None
		}
	}
}

/// The bytes of an offered jar.
async fn download(offered: &Offer) -> Result<Vec<u8>> {
	let response = net::client()
		.get(&offered.url)
		.send()
		.await
		.with_context(|| format!("GET {}", offered.url))?;
	if !response.status().is_success() {
		bail!("{} answered {}", offered.url, response.status());
	}
	Ok(response.bytes().await?.to_vec())
}

/// Writes a checked jar into `dir` and returns where it is.
fn keep(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
	std::fs::create_dir_all(dir)?;
	let path = dir.join(name);
	// written beside it and renamed, so a half-written jar is never played
	let partial = dir.join(format!("{name}.part"));
	std::fs::write(&partial, bytes)?;
	std::fs::rename(&partial, &path)?;
	Ok(path)
}

/// Removes every fetched jar in `dir` but `keep`.
fn drop_older(dir: &Path, edition: Edition, keep: &Path) {
	let prefix = jar_name(edition, "");
	let prefix = prefix.trim_end_matches(".jar");
	let Ok(entries) = std::fs::read_dir(dir) else { return };
	for entry in entries.flatten() {
		let name = entry.file_name().to_string_lossy().to_string();
		let jar = Path::new(&name).extension().is_some_and(|e| e.eq_ignore_ascii_case("jar"));
		if entry.path() != keep && name.starts_with(prefix) && jar {
			let _ = std::fs::remove_file(entry.path());
		}
	}
}

#[cfg(test)]
#[path = "modupdate_tests.rs"]
mod tests;

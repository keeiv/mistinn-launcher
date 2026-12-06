//! The shader pack used on the strongest graphics cards: Meridian, taken from the latest release of
//! its own repository on GitHub and checked against the SHA-256 GitHub records for the file.

use crate::net;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;

/// The repository whose releases hold the pack.
const REPO: &str = "keeiv/meridian-shaders";
/// The largest file taken as the pack: Meridian is well under a megabyte, and nothing near this is one.
const MAX_SIZE: u64 = 16 * 1024 * 1024;
/// How long the look for the latest release may take before the game goes on without shaders.
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the pack itself may take to arrive.
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);

/// A release as GitHub's API describes it; only what the check reads.
#[derive(Debug, Deserialize)]
struct Release {
	tag_name: String,
	#[serde(default)]
	draft: bool,
	#[serde(default)]
	prerelease: bool,
	#[serde(default)]
	assets: Vec<Asset>,
}

/// One file of a release.
#[derive(Debug, Deserialize)]
struct Asset {
	name: String,
	browser_download_url: String,
	#[serde(default)]
	digest: Option<String>,
	size: u64,
}

/// The pack a release offers, ready to fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
	pub version: String,
	pub file: String,
	pub url: String,
	pub sha256: String,
}

/// Whether `text` is a plain X.Y.Z version.
fn plain_version(text: &str) -> bool {
	let parts: Vec<&str> = text.split('.').collect();
	parts.len() == 3
		&& parts
			.iter()
			.all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// What `release` offers: nothing unless it is a published release tagged vX.Y.Z that carries exactly
/// `Meridian-X.Y.Z.zip` at the expected address, of a believable size, with a SHA-256 digest.
fn offer(release: &Release) -> Option<Offer> {
	if release.draft || release.prerelease {
		return None;
	}
	let version = release.tag_name.strip_prefix('v')?;
	if !plain_version(version) {
		return None;
	}
	let file = format!("Meridian-{version}.zip");
	let found = release.assets.iter().find(|a| a.name == file)?;
	let url = format!("https://github.com/{REPO}/releases/download/v{version}/{file}");
	if found.browser_download_url != url || found.size == 0 || found.size > MAX_SIZE {
		return None;
	}
	let sha256 = found.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
	if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
		return None;
	}
	Some(Offer {
		version: version.to_string(),
		file,
		url,
		sha256,
	})
}

/// The pack of the latest release, or `None` when it cannot be learned or is not as expected.
pub async fn latest() -> Option<Offer> {
	let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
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
	let release: Release = response.json().await.ok()?;
	offer(&release)
}

/// The version in a pack's file name, `Meridian-X.Y.Z.zip`, as numbers.
fn version_of(name: &str) -> Option<[u32; 3]> {
	let version = name.strip_prefix("Meridian-")?.strip_suffix(".zip")?;
	if !plain_version(version) {
		return None;
	}
	let mut parts = version.split('.').map(|p| p.parse::<u32>().ok());
	Some([parts.next()??, parts.next()??, parts.next()??])
}

/// The newest Meridian pack already in `folder`, for when the latest release cannot be learned.
pub fn kept(folder: &Path) -> Option<String> {
	std::fs::read_dir(folder)
		.ok()?
		.flatten()
		.filter(|entry| entry.metadata().is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_SIZE))
		.filter_map(|entry| {
			let name = entry.file_name().to_string_lossy().to_string();
			version_of(&name).map(|version| (version, name))
		})
		.max()
		.map(|(_, name)| name)
}

/// Whether the file at `path` is the one `offered`.
fn matches(path: &Path, offered: &Offer) -> bool {
	std::fs::read(path).is_ok_and(|bytes| hex::encode(Sha256::digest(&bytes)) == offered.sha256)
}

/// Puts the offered pack into `folder` (the instance's shaderpacks): kept as it is when already there and
/// whole, fetched otherwise, and written only once its SHA-256 is the one the release records.
pub async fn install(offered: &Offer, folder: &Path) -> Result<()> {
	let path = folder.join(&offered.file);
	if matches(&path, offered) {
		return Ok(());
	}
	let response = net::client()
		.get(&offered.url)
		.timeout(FETCH_TIMEOUT)
		.send()
		.await
		.with_context(|| format!("fetching {}", offered.url))?
		.error_for_status()
		.with_context(|| format!("fetching {}", offered.url))?;
	let bytes = response.bytes().await.with_context(|| format!("reading {}", offered.url))?;
	if bytes.len() as u64 > MAX_SIZE {
		bail!("{} is {} bytes, more than a shader pack is", offered.file, bytes.len());
	}
	let got = hex::encode(Sha256::digest(&bytes));
	if got != offered.sha256 {
		bail!("{} arrived with SHA-256 {got}, not {}", offered.file, offered.sha256);
	}
	std::fs::create_dir_all(folder)?;
	std::fs::write(&path, &bytes).with_context(|| format!("writing {}", path.display()))?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	const DIGEST: &str = "sha256:09ae641e21bbd3c5cfa9879d14fefaca24fea727eebb569178262e507e66f673";

	fn release(tag: &str, name: &str, url: &str, digest: Option<&str>, size: u64) -> Release {
		Release {
			tag_name: tag.to_string(),
			draft: false,
			prerelease: false,
			assets: vec![Asset {
				name: name.to_string(),
				browser_download_url: url.to_string(),
				digest: digest.map(String::from),
				size,
			}],
		}
	}

	fn good() -> Release {
		release(
			"v0.1.0",
			"Meridian-0.1.0.zip",
			"https://github.com/keeiv/meridian-shaders/releases/download/v0.1.0/Meridian-0.1.0.zip",
			Some(DIGEST),
			90_000,
		)
	}

	#[test]
	fn a_published_release_with_the_expected_zip_is_offered() {
		let found = offer(&good()).unwrap();
		assert_eq!(found.version, "0.1.0");
		assert_eq!(found.file, "Meridian-0.1.0.zip");
		assert_eq!(found.sha256.len(), 64);
		assert!(crate::pack::safe_file_name(&found.file));
	}

	#[test]
	fn anything_else_is_not() {
		let mut draft = good();
		draft.draft = true;
		assert_eq!(offer(&draft), None);
		let mut early = good();
		early.prerelease = true;
		assert_eq!(offer(&early), None);
		let elsewhere = release(
			"v0.1.0",
			"Meridian-0.1.0.zip",
			"https://example.com/Meridian-0.1.0.zip",
			Some(DIGEST),
			90_000,
		);
		assert_eq!(offer(&elsewhere), None);
		let unsigned = release(
			"v0.1.0",
			"Meridian-0.1.0.zip",
			"https://github.com/keeiv/meridian-shaders/releases/download/v0.1.0/Meridian-0.1.0.zip",
			None,
			90_000,
		);
		assert_eq!(offer(&unsigned), None);
		let huge = release(
			"v0.1.0",
			"Meridian-0.1.0.zip",
			"https://github.com/keeiv/meridian-shaders/releases/download/v0.1.0/Meridian-0.1.0.zip",
			Some(DIGEST),
			MAX_SIZE + 1,
		);
		assert_eq!(offer(&huge), None);
		for tag in ["0.1.0", "v0.1", "v0.1.0-beta", "v../x", "v1.2.3/../.."] {
			let odd = release(
				tag,
				"Meridian-0.1.0.zip",
				"https://github.com/keeiv/meridian-shaders/releases/download/v0.1.0/Meridian-0.1.0.zip",
				Some(DIGEST),
				90_000,
			);
			assert_eq!(offer(&odd), None, "{tag}");
		}
	}

	#[test]
	fn the_newest_pack_on_disk_is_the_one_kept() {
		let dir = std::env::temp_dir().join(format!("mistinn-shaderpack-kept-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		assert_eq!(kept(&dir), None);
		for name in [
			"Meridian-0.1.0.zip",
			"Meridian-0.10.0.zip",
			"Meridian-0.9.3.zip",
			"Other-9.9.9.zip",
			"Meridian-x.zip",
		] {
			std::fs::write(dir.join(name), b"pack").unwrap();
		}
		std::fs::write(dir.join("Meridian-1.0.0.zip"), b"").unwrap();
		assert_eq!(kept(&dir), Some("Meridian-0.10.0.zip".to_string()));
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// Against GitHub itself (run with `cargo test -- --ignored`): the latest release is offered and
	/// arrives whole.
	#[tokio::test]
	#[ignore = "reaches GitHub over the network"]
	async fn the_latest_release_is_offered_and_arrives_whole() {
		let offered = latest().await.expect("a release that is offered");
		println!("{} {}", offered.file, offered.sha256);
		let dir = std::env::temp_dir().join(format!("mistinn-shaderpack-live-{}", std::process::id()));
		install(&offered, &dir).await.unwrap();
		assert!(matches(&dir.join(&offered.file), &offered));
		assert_eq!(kept(&dir), Some(offered.file.clone()));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn a_pack_already_there_and_whole_is_kept() {
		let dir = std::env::temp_dir().join(format!("mistinn-shaderpack-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let bytes = b"not really a zip";
		let offered = Offer {
			version: "0.1.0".to_string(),
			file: "Meridian-0.1.0.zip".to_string(),
			url: String::new(),
			sha256: hex::encode(Sha256::digest(bytes)),
		};
		assert!(!matches(&dir.join(&offered.file), &offered));
		std::fs::write(dir.join(&offered.file), bytes).unwrap();
		assert!(matches(&dir.join(&offered.file), &offered));
		std::fs::write(dir.join(&offered.file), b"something else").unwrap();
		assert!(!matches(&dir.join(&offered.file), &offered));
		let _ = std::fs::remove_dir_all(&dir);
	}
}

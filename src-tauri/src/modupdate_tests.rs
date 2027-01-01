//! Tests of the mod-update module: which releases are offered, which jars play here, and which
//! fetched jar wins.

use super::*;
use std::io::Write as _;

/// A version one patch above the built-in one, so the tests hold whatever version is built in.
fn next_patch() -> String {
	let [a, b, c] = parse(BUILT_IN).unwrap();
	format!("{a}.{b}.{}", c + 1)
}

/// A jar holding one text file.
fn jar_with(entry: &str, text: &str) -> Vec<u8> {
	let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
	zip.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
	zip.write_all(text.as_bytes()).unwrap();
	zip.finish().unwrap().into_inner()
}

/// A gilded jar naming itself `version` and asking for `minecraft`.
fn gilded_jar(version: &str, minecraft: &str) -> Vec<u8> {
	jar_with(
		"fabric.mod.json",
		&format!(r#"{{"id": "mistinn", "version": "{version}", "depends": {{"minecraft": "{minecraft}"}}}}"#),
	)
}

/// A frostsilver jar naming itself `version`, asking for `minecraft` and `NeoForge` `loader`.
fn frost_jar(version: &str, minecraft: &str, loader: &str) -> Vec<u8> {
	jar_with(
		"META-INF/neoforge.mods.toml",
		&format!(
			"[[mods]]\nmodId = \"mistinn\"\nversion = \"{version}\"\n\n\
			[[dependencies.mistinn]]\nmodId = \"neoforge\"\ntype = \"required\"\nversionRange = \"{loader}\"\n\n\
			[[dependencies.mistinn]]\nmodId = \"minecraft\"\ntype = \"required\"\nversionRange = \"{minecraft}\"\n"
		),
	)
}

/// A published release of `version` carrying exactly its expected jar.
fn release(edition: Edition, version: &str, digest: Option<&str>) -> Release {
	let name = jar_name(edition, version);
	Release {
		tag_name: format!("v{version}"),
		draft: false,
		prerelease: false,
		assets: vec![ReleaseAsset {
			browser_download_url: format!("https://github.com/{}/releases/download/v{version}/{name}", repo(edition)),
			name,
			digest: digest.map(str::to_string),
			size: 1000,
		}],
	}
}

/// A well-formed SHA-256 digest as GitHub writes it.
const DIGEST: &str = "sha256:09ae641e21bbd3c5cfa9879d14fefaca24fea727eebb569178262e507e66f673";

/// A newer release of either edition is offered, with its own jar, address and digest.
#[test]
fn a_newer_release_is_offered_with_its_digest() {
	let version = next_patch();
	let found = offer(&release(Edition::Gilded, &version, Some(DIGEST)), Edition::Gilded, BUILT_IN).unwrap();
	assert_eq!(found.version, version);
	assert_eq!(found.name, format!("mistinn-{version}.jar"));
	assert_eq!(found.sha256.len(), 64);
	let frost = offer(
		&release(Edition::Frostsilver, &version, Some(DIGEST)),
		Edition::Frostsilver,
		BUILT_IN,
	)
	.unwrap();
	assert_eq!(frost.name, format!("mistinn-neoforge-{version}.jar"));
	assert!(frost
		.url
		.starts_with("https://github.com/keeiv/mistinn-exile-neoforge/releases/download/"));
}

/// The version in use, or an older one, is never offered.
#[test]
fn the_same_or_an_older_release_is_not_offered() {
	assert!(offer(&release(Edition::Gilded, BUILT_IN, Some(DIGEST)), Edition::Gilded, BUILT_IN).is_none());
	assert!(offer(&release(Edition::Gilded, "0.0.1", Some(DIGEST)), Edition::Gilded, BUILT_IN).is_none());
}

/// A release with no digest, a jar elsewhere, a prerelease or the other edition's jar is refused.
#[test]
fn a_release_without_a_digest_or_at_another_address_is_refused() {
	let version = next_patch();
	assert!(offer(&release(Edition::Gilded, &version, None), Edition::Gilded, BUILT_IN).is_none());
	let mut moved = release(Edition::Gilded, &version, Some(DIGEST));
	moved.assets[0].browser_download_url = format!("https://example.com/mistinn-{version}.jar");
	assert!(offer(&moved, Edition::Gilded, BUILT_IN).is_none());
	let mut draft = release(Edition::Gilded, &version, Some(DIGEST));
	draft.prerelease = true;
	assert!(offer(&draft, Edition::Gilded, BUILT_IN).is_none());
	// a frostsilver jar in the gilded repository is not the gilded jar
	let wrong = release(Edition::Frostsilver, &version, Some(DIGEST));
	assert!(offer(&wrong, Edition::Gilded, BUILT_IN).is_none());
}

/// A gilded jar plays only when it is the version offered and asks for this launcher's game.
#[test]
fn a_gilded_jar_must_be_the_version_and_ask_for_this_game() {
	let version = next_patch();
	assert_eq!(unplayable(&gilded_jar(&version, "~26.3"), Edition::Gilded, &version), None);
	assert!(unplayable(&gilded_jar(&version, "~26.4"), Edition::Gilded, &version).is_some());
	assert!(unplayable(&gilded_jar("9.9.9", "~26.3"), Edition::Gilded, &version).is_some());
	assert!(unplayable(b"not a jar", Edition::Gilded, &version).is_some());
}

/// A frostsilver jar plays only on this launcher's game and `NeoForge` build.
#[test]
fn a_frostsilver_jar_must_fit_this_game_and_this_neoforge() {
	let version = next_patch();
	assert_eq!(
		unplayable(&frost_jar(&version, "[26.3,26.4)", "[26.3,)"), Edition::Frostsilver, &version),
		None
	);
	assert!(unplayable(&frost_jar(&version, "[26.4,26.5)", "[26.3,)"), Edition::Frostsilver, &version).is_some());
	assert!(unplayable(&frost_jar(&version, "[26.3,26.4)", "[26.3.0.999,)"), Edition::Frostsilver, &version).is_some());
	assert!(unplayable(&frost_jar("9.9.9", "[26.3,26.4)", "[26.3,)"), Edition::Frostsilver, &version).is_some());
}

/// 森語 has no built-in copy: its first release is offered, its jar must be itself, and a fetched one is kept.
#[test]
fn woodland_comes_from_its_releases_alone() {
	let first = offer(
		&release(Edition::Woodland, "0.1.0", Some(DIGEST)),
		Edition::Woodland,
		floor(Edition::Woodland),
	)
	.unwrap();
	assert_eq!(
		first.url,
		"https://github.com/keeiv/mistinn-woodland/releases/download/v0.1.0/woodland-0.1.0.jar"
	);
	let jar = jar_with(
		"fabric.mod.json",
		r#"{"id": "woodland", "version": "0.1.0", "depends": {"minecraft": "~26.3"}}"#,
	);
	assert_eq!(unplayable(&jar, Edition::Woodland, "0.1.0"), None);
	assert!(unplayable(&jar, Edition::Gilded, "0.1.0").is_some());
	assert!(unplayable(&gilded_jar("0.1.0", "~26.3"), Edition::Woodland, "0.1.0").is_some());
	let dir = std::env::temp_dir().join(format!("mistinn-woodland-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	std::fs::write(dir.join("woodland-0.1.0.jar"), b"x").unwrap();
	drop_caught_up(&dir, Edition::Woodland);
	assert_eq!(newest_in(&dir, Edition::Woodland).unwrap().version, "0.1.0");
	std::fs::remove_dir_all(&dir).unwrap();
}

/// `NeoForge` versions compare number by number, and 26.3 is followed by 26.4.
#[test]
fn neoforge_versions_compare_number_by_number() {
	assert!(not_after("26.3", "26.3.0.118"));
	assert!(not_after("26.3.0.118", "26.3.0.118"));
	assert!(!not_after("26.3.0.119", "26.3.0.118"));
	assert!(!not_after("", "26.3.0.118"));
	assert_eq!(next_minor("26.3").as_deref(), Some("26.4"));
}

/// Of the fetched jars the newest wins, and dropping the rest keeps only it.
#[test]
fn the_newest_fetched_jar_wins_and_the_built_in_one_is_never_beaten_by_older() {
	let dir = std::env::temp_dir().join(format!("mistinn-modupdate-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	let next = next_patch();
	let [a, b, c] = parse(BUILT_IN).unwrap();
	let later = format!("{a}.{b}.{}", c + 2);
	for name in [
		"mistinn-0.0.1.jar".to_string(),
		format!("mistinn-{next}.jar"),
		format!("mistinn-{later}.jar"),
		format!("mistinn-neoforge-{later}.jar"),
		"mistinn-notes.jar".to_string(),
	] {
		std::fs::write(dir.join(name), b"x").unwrap();
	}
	let found = newest_in(&dir, Edition::Gilded).unwrap();
	assert_eq!(found.version, later);
	drop_older(&dir, Edition::Gilded, &found.path);
	assert!(dir.join(format!("mistinn-{later}.jar")).exists());
	assert!(!dir.join(format!("mistinn-{next}.jar")).exists());
	std::fs::remove_dir_all(&dir).unwrap();
}

/// Fetched jars the built-in one has caught up with go: the gilded one of the built-in version too, the frostsilver
/// one of it only once a start has taken it; newer ones stay.
#[test]
fn jars_the_built_in_one_caught_up_with_are_dropped() {
	let dir = std::env::temp_dir().join(format!("mistinn-caught-up-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	let next = next_patch();
	for edition in [Edition::Gilded, Edition::Frostsilver] {
		for version in ["0.0.1", BUILT_IN, next.as_str()] {
			std::fs::write(dir.join(jar_name(edition, version)), b"x").unwrap();
		}
	}
	drop_caught_up(&dir, Edition::Gilded);
	drop_caught_up(&dir, Edition::Frostsilver);
	assert!(!dir.join(jar_name(Edition::Gilded, "0.0.1")).exists());
	assert!(!dir.join(jar_name(Edition::Gilded, BUILT_IN)).exists());
	assert!(dir.join(jar_name(Edition::Gilded, &next)).exists());
	assert!(!dir.join(jar_name(Edition::Frostsilver, "0.0.1")).exists());
	assert!(dir.join(jar_name(Edition::Frostsilver, BUILT_IN)).exists());
	assert!(dir.join(jar_name(Edition::Frostsilver, &next)).exists());
	std::fs::remove_dir_all(&dir).unwrap();
}

/// A jar turned away is remembered by version and digest: the same upload is not fetched again, a new one is.
#[test]
fn a_jar_turned_away_is_not_fetched_again() {
	let dir = std::env::temp_dir().join(format!("mistinn-turned-away-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let next = next_patch();
	let offered = offer(&release(Edition::Frostsilver, &next, Some(DIGEST)), Edition::Frostsilver, BUILT_IN).unwrap();
	assert!(!turned_away(&dir, &offered));
	turn_away(&dir, &offered);
	assert!(turned_away(&dir, &offered));
	let reuploaded = Offer {
		sha256: "0".repeat(64),
		..offered.clone()
	};
	assert!(!turned_away(&dir, &reuploaded));
	std::fs::remove_dir_all(&dir).unwrap();
}

/// The jars of real releases, in the folder `MISTINN_RELEASE_JARS` names, play here: run by hand
/// before a launcher release, with `cargo test -- --ignored`.
#[test]
#[ignore = "needs the release jars downloaded beside it"]
fn real_release_jars_play_here() {
	let dir = PathBuf::from(std::env::var("MISTINN_RELEASE_JARS").expect("MISTINN_RELEASE_JARS"));
	for edition in [Edition::Gilded, Edition::Frostsilver] {
		let jar = std::fs::read(dir.join(jar_name(edition, BUILT_IN))).unwrap();
		assert_eq!(unplayable(&jar, edition, BUILT_IN), None, "{edition:?}");
	}
}

/// Every release in the folder `MISTINN_RELEASE_JARS` names is made out of the one before it, from GitHub: run by hand
/// with `cargo test -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "needs some releases downloaded beside it, and the network"]
async fn real_releases_are_made_out_of_the_ones_before() {
	let dir = PathBuf::from(std::env::var("MISTINN_RELEASE_JARS").expect("MISTINN_RELEASE_JARS"));
	let mut versions: Vec<[u32; 3]> = std::fs::read_dir(&dir)
		.unwrap()
		.filter_map(|e| parse(e.ok()?.file_name().to_str()?.strip_prefix("mistinn-")?.strip_suffix(".jar")?))
		.collect();
	versions.sort_unstable();
	let named = |v: &[u32; 3]| format!("{}.{}.{}", v[0], v[1], v[2]);
	for pair in versions.windows(2) {
		let (old, new) = (named(&pair[0]), named(&pair[1]));
		let read = |v: &str| std::fs::read(dir.join(jar_name(Edition::Gilded, v))).unwrap();
		let (before, after) = (read(&old), read(&new));
		let name = jar_name(Edition::Gilded, &new);
		let url = format!("https://github.com/{}/releases/download/v{new}/{name}", repo(Edition::Gilded));
		let began = std::time::Instant::now();
		let (made, fetched) = crate::patch::make(&url, after.len() as u64, &before).await.unwrap();
		println!(
			"{old} -> {new}: {fetched} bytes of {}, {} ms",
			after.len(),
			began.elapsed().as_millis()
		);
		assert!(made == after, "{new} came out otherwise");
	}
}

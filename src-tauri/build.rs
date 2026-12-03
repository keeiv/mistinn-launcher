//! Build script: reads which 霧宿 mod and which Rust Anchor Kit to embed, and compiles the icons in.

use std::path::Path;

/// The 霧宿 mod and Rust Anchor Kit are built into the launcher, both from `resources/mods`.
/// `scripts/fetch-mod.ps1` puts the mod there: the jar of one of its GitHub Releases as `mistinn.jar`,
/// and its version in `mistinn.version`. `scripts/build-kit.ps1` builds the kit from `kit/` and puts it
/// there as `anchorkit.jar`, with its version in `anchorkit.version`.
fn main() {
	let dir = Path::new("resources/mods");
	for file in ["mistinn.jar", "mistinn.version", "anchorkit.jar", "anchorkit.version"] {
		println!("cargo:rerun-if-changed=resources/mods/{file}");
	}
	// the window and installer icons are compiled into the binary: rebuild when they change
	println!("cargo:rerun-if-changed=icons");
	// a release build carries its tag and source commit, for the launcher to compare with the latest release
	println!("cargo:rerun-if-env-changed=MISTINN_RELEASE_TAG");
	println!("cargo:rerun-if-env-changed=MISTINN_BUILD_COMMIT");
	let version = version_in(&dir.join("mistinn.version"));
	assert!(
		version.is_some() && dir.join("mistinn.jar").is_file(),
		"the 霧宿 mod is missing: run scripts/fetch-mod.ps1 first (it writes resources/mods/mistinn.jar and mistinn.version)"
	);
	let kit = version_in(&dir.join("anchorkit.version"));
	assert!(
		kit.is_some() && dir.join("anchorkit.jar").is_file(),
		"Rust Anchor Kit is missing: run scripts/build-kit.ps1 first (it builds kit/ and writes resources/mods/anchorkit.jar and anchorkit.version)"
	);
	println!("cargo:rustc-env=MISTINN_MOD_VERSION={}", version.unwrap_or_default());
	println!("cargo:rustc-env=ANCHORKIT_VERSION={}", kit.unwrap_or_default());
	tauri_build::build();
}

/// The x.y.z version a file holds, or `None` when it is missing or holds anything else.
fn version_in(file: &Path) -> Option<String> {
	let version = std::fs::read_to_string(file).ok()?.trim().to_string();
	let parts: Vec<&str> = version.split('.').collect();
	let valid = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
	valid.then_some(version)
}

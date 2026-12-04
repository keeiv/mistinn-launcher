//! The screenshots of an instance, for the window's screenshot wall. The pictures themselves reach the page through
//! the launcher's own `shot:` address (see [`serve`]), straight from the instance's `screenshots` folder, so nothing is
//! copied or converted. Rust Anchor Kit names a screenshot after the world and the block it was taken at, after the
//! time the game puts first; the wall reads that back.

use crate::paths;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The most screenshots the wall shows, the newest first.
const MOST: usize = 60;

/// One screenshot as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shot {
	/// The file name, which is how the window asks for it.
	pub name: String,
	/// When it was taken, in seconds since 1970.
	pub time: u64,
	/// The world or server it was taken in, when the kit named it.
	pub place: String,
	/// The block it was taken at, when the kit named it.
	pub at: Option<[i64; 3]>,
	/// Where the page loads the picture from.
	pub url: String,
}

/// A screenshot file name the launcher may read, show or copy: one plain `.png` name in the folder.
pub fn safe_name(name: &str) -> bool {
	let plain = Path::new(name).file_name().is_some_and(|n| n == std::ffi::OsStr::new(name));
	plain
		&& !name.starts_with('.')
		&& !name.contains(['/', '\\', ':'])
		&& Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))
}

/// An instance folder name the `shot:` address may reach into: the launcher's own names only.
fn safe_instance(name: &str) -> bool {
	!name.is_empty()
		&& name.len() <= 64
		&& name
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_')
		&& !name.starts_with('.')
}

/// The place and block a kit-named screenshot was taken at, read from its name: the game's time
/// (`2026-12-04_10.11.12`), then `_<place>` when there was one, then `_<x>_<y>_<z>`, and ` (2)` for a second shot in
/// the same second. A name the game gave alone has neither.
pub fn read_name(name: &str) -> (String, Option<[i64; 3]>) {
	let stem = name.strip_suffix(".png").or_else(|| name.strip_suffix(".PNG")).unwrap_or(name);
	let stem = match stem.rfind(" (") {
		Some(i) if stem.ends_with(')') => &stem[..i],
		_ => stem,
	};
	// the time is nineteen characters, all ASCII
	let Some(rest) = stem.get(19..).and_then(|r| r.strip_prefix('_')) else {
		return (String::new(), None);
	};
	let parts: Vec<&str> = rest.rsplitn(4, '_').collect();
	if parts.len() < 3 {
		return (String::new(), None);
	}
	let numbers: Option<Vec<i64>> = parts[..3].iter().map(|p| p.parse().ok()).collect();
	let Some(numbers) = numbers else {
		return (String::new(), None);
	};
	let place = parts.get(3).map_or("", |p| p.trim()).to_string();
	(place, Some([numbers[2], numbers[1], numbers[0]]))
}

/// The screenshots folder of an instance.
fn folder(instance: &str) -> PathBuf {
	paths::instance(instance).join("screenshots")
}

/// The newest screenshots of an instance.
pub fn list(instance: &str) -> Vec<Shot> {
	let mut out: Vec<Shot> = std::fs::read_dir(folder(instance))
		.into_iter()
		.flatten()
		.flatten()
		.filter_map(|entry| {
			let name = entry.file_name().to_str()?.to_string();
			if !safe_name(&name) || !entry.file_type().ok()?.is_file() {
				return None;
			}
			let time = entry.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
			let (place, at) = read_name(&name);
			Some(Shot {
				url: url(instance, &name),
				name,
				time,
				place,
				at,
			})
		})
		.collect();
	out.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.name.cmp(&a.name)));
	out.truncate(MOST);
	out
}

/// Where the page loads a screenshot from: the launcher's `shot:` address, which the Windows web view reaches as
/// `http://shot.localhost/`.
fn url(instance: &str, name: &str) -> String {
	let base = if cfg!(windows) {
		"http://shot.localhost"
	} else {
		"shot://localhost"
	};
	format!("{base}/{instance}/{}", encode(name))
}

/// A name as one part of an address, every byte but plain letters and digits written as `%XX`.
fn encode(text: &str) -> String {
	text.bytes()
		.map(|b| {
			if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_' {
				(b as char).to_string()
			} else {
				format!("%{b:02X}")
			}
		})
		.collect()
}

/// An address part with its `%XX` turned back into bytes; `None` when it is not proper UTF-8 or a `%` is broken.
fn decode(text: &str) -> Option<String> {
	let bytes = text.as_bytes();
	let mut out = Vec::with_capacity(bytes.len());
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'%' {
			let hex = text.get(i + 1..i + 3)?;
			out.push(u8::from_str_radix(hex, 16).ok()?);
			i += 3;
		} else {
			out.push(bytes[i]);
			i += 1;
		}
	}
	String::from_utf8(out).ok()
}

/// The file a screenshot of an instance is kept in, when the names are ones the launcher may use and it is there.
pub fn file(instance: &str, name: &str) -> Option<PathBuf> {
	if !safe_instance(instance) || !safe_name(name) {
		return None;
	}
	let path = folder(instance).join(name);
	path.is_file().then_some(path)
}

/// Answers the page's `shot:` address `/<instance>/<name>` with the picture, and anything else with 404.
pub fn serve(path: &str) -> tauri::http::Response<Vec<u8>> {
	let found = path
		.trim_start_matches('/')
		.split_once('/')
		.and_then(|(instance, name)| Some((instance.to_string(), decode(name)?)))
		.and_then(|(instance, name)| file(&instance, &name))
		.and_then(|file| std::fs::read(file).ok());
	let builder = tauri::http::Response::builder();
	match found {
		Some(bytes) => builder
			.status(200)
			.header("Content-Type", "image/png")
			.header("Cache-Control", "max-age=3600")
			.body(bytes),
		None => builder.status(404).body(vec![]),
	}
	.unwrap_or_else(|_| tauri::http::Response::new(vec![]))
}

/// Puts a screenshot on the clipboard as a picture, for pasting into a chat or a paint program. Windows'
/// own clipboard takes it through PowerShell, which every Windows has, without a window of its own.
pub fn copy(path: &Path) -> anyhow::Result<()> {
	if !cfg!(windows) {
		anyhow::bail!("只有 Windows 能把截圖複製到剪貼簿。");
	}
	let script = "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; \
		$image = [System.Drawing.Image]::FromFile($env:MISTINN_SHOT); \
		[System.Windows.Forms.Clipboard]::SetImage($image); $image.Dispose()";
	let mut command = std::process::Command::new("powershell");
	command
		.args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
		// the path goes through the environment, so no name can be read as part of the script
		.env("MISTINN_SHOT", path);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt as _;
		// CREATE_NO_WINDOW: no console flashes up
		command.creation_flags(0x0800_0000);
	}
	let status = command.status()?;
	if !status.success() {
		anyhow::bail!("截圖沒能放上剪貼簿（{status}）。");
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn kit_names_read_back() {
		assert_eq!(
			read_name("2026-12-04_10.11.12_霧宿 第一個_120_64_-35.png"),
			("霧宿 第一個".to_string(), Some([120, 64, -35]))
		);
		assert_eq!(read_name("2026-12-04_10.11.12_1_2_3 (2).png"), (String::new(), Some([1, 2, 3])));
		assert_eq!(read_name("2026-12-04_10.11.12.png"), (String::new(), None));
		assert_eq!(read_name("2026-12-04_10.11.12_2.png"), (String::new(), None));
		assert_eq!(read_name("my picture.png"), (String::new(), None));
	}

	#[test]
	fn only_plain_names_are_taken() {
		assert!(safe_name("2026-12-04_10.11.12.png"));
		for bad in ["../x.png", "a/b.png", "x.jpg", ".png", "C:x.png", "a\\b.png"] {
			assert!(!safe_name(bad), "{bad}");
		}
		assert!(safe_instance("mistinn-frostsilver"));
		assert!(safe_instance("play-1.21.11"));
		for bad in ["", "..", "../x", "a/b", ".hidden"] {
			assert!(!safe_instance(bad), "{bad}");
		}
	}

	#[test]
	fn addresses_round_trip() {
		let name = "2026-12-04_10.11.12_霧宿 (2)_1_2_3.png";
		assert_eq!(decode(&encode(name)).as_deref(), Some(name));
		assert_eq!(decode("%E9%9C%A7"), Some("霧".to_string()));
		assert_eq!(decode("%zz"), None);
		assert_eq!(decode("%E9"), None);
	}
}

//! What a signed-in account wears: its skin and its capes, read from and changed at Minecraft
//! services (the account's own profile, as minecraft.wiki documents it under "Mojang API"). A cape
//! can only be chosen among the ones the account owns.
//!
//! The skin and cape worn are also kept as files beside the offline skins, so the 霧宿 mod can be
//! handed them: a room asks nobody for an account, so nobody in it can be looked up on Mojang's
//! skin servers, and the mod passes the images round itself.

use crate::net;
use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

/// The signed-in account's own profile at Minecraft services: what it wears, and where that is changed.
const PROFILE: &str = "https://api.minecraftservices.com/minecraft/profile";
/// Mojang's skin and cape images come from here and nowhere else.
const TEXTURES: &str = "https://textures.minecraft.net/";
/// The largest image taken from the texture server: a skin or cape is a few kilobytes.
const MAX_IMAGE: usize = 64 * 1024;

/// A cape the account owns.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Cape {
	pub id: String,
	/// The name Mojang gives it ("Migrator", "Vanilla", ...).
	pub name: String,
	pub worn: bool,
	/// The cape's sheet as a PNG data URL, for the preview.
	pub image: Option<String>,
}

/// What an account wears and owns, as the window shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Wardrobe {
	/// The skin as a PNG data URL; none for the default skin.
	pub skin: Option<String>,
	pub slim_arms: bool,
	pub capes: Vec<Cape>,
}

/// What the profile says is worn, before any image is fetched.
#[derive(Debug, PartialEq, Eq)]
struct Worn {
	skin: Option<(String, bool)>,
	capes: Vec<(String, String, bool, String)>,
}

/// Reads the skin worn and the capes owned out of a profile answer.
fn read(profile: &Value) -> Worn {
	let active = |v: &Value| v["state"].as_str() == Some("ACTIVE");
	let skin = profile["skins"]
		.as_array()
		.and_then(|skins| skins.iter().find(|s| active(s)))
		.and_then(|s| {
			Some((
				s["url"].as_str()?.to_string(),
				s["variant"].as_str().is_some_and(|v| v.eq_ignore_ascii_case("slim")),
			))
		});
	let capes = profile["capes"].as_array().into_iter().flatten();
	let capes = capes
		.filter_map(|c| {
			Some((
				c["id"].as_str()?.to_string(),
				c["alias"].as_str().unwrap_or("cape").to_string(),
				active(c),
				c["url"].as_str()?.to_string(),
			))
		})
		.collect();
	Worn { skin, capes }
}

/// Mojang's texture links are sometimes plain http: asked for over https, from Mojang's own server
/// only.
fn texture_url(url: &str) -> Result<String> {
	let secure = url.replacen("http://", "https://", 1);
	if !secure.starts_with(TEXTURES) {
		bail!("a texture that is not on Mojang's texture server: {url}");
	}
	Ok(secure)
}

/// Whether `bytes` is a PNG of exactly this size, read from its header.
fn is_png(bytes: &[u8], width: u32, height: u32) -> bool {
	bytes.len() >= 24
		&& bytes.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'])
		&& bytes[16..20] == width.to_be_bytes()
		&& bytes[20..24] == height.to_be_bytes()
}

/// Fetches a skin or a cape from Mojang's texture server.
async fn image(url: &str) -> Result<Vec<u8>> {
	let response = net::client().get(texture_url(url)?).send().await?.error_for_status()?;
	let bytes = response.bytes().await?;
	if bytes.len() > MAX_IMAGE {
		bail!("the texture is larger than any skin or cape");
	}
	Ok(bytes.to_vec())
}

/// A PNG as a data URL, the way the window shows images.
fn data_url(png: &[u8]) -> String {
	use base64::Engine;
	format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// Where an account's worn skin, its slim-arms marker and its worn cape are kept.
fn files(uuid: &str) -> (PathBuf, PathBuf, PathBuf) {
	let dir = paths::root().join("skins");
	let id: String = uuid.chars().filter(char::is_ascii_hexdigit).collect();
	(
		dir.join(format!("account-{id}.png")),
		dir.join(format!("account-{id}.slim")),
		dir.join(format!("account-{id}-cape.png")),
	)
}

/// Keeps what is worn as files, and takes away what is no longer worn.
fn keep(uuid: &str, skin: Option<(&[u8], bool)>, cape: Option<&[u8]>) -> Result<()> {
	let (skin_file, slim_file, cape_file) = files(uuid);
	if let Some(dir) = skin_file.parent() {
		std::fs::create_dir_all(dir)?;
	}
	let _ = std::fs::remove_file(&slim_file);
	match skin {
		Some((png, slim)) => {
			std::fs::write(&skin_file, png)?;
			if slim {
				std::fs::write(&slim_file, b"")?;
			}
		}
		None => {
			let _ = std::fs::remove_file(&skin_file);
		}
	}
	match cape {
		Some(png) => std::fs::write(&cape_file, png)?,
		None => {
			let _ = std::fs::remove_file(&cape_file);
		}
	}
	Ok(())
}

/// What the 霧宿 mod is handed for a signed-in account, from the files last kept: the skin with
/// whether its arms are slim, and the cape.
pub fn for_mod(uuid: &str) -> (Option<(PathBuf, bool)>, Option<PathBuf>) {
	let (skin_file, slim_file, cape_file) = files(uuid);
	(
		skin_file.is_file().then(|| (skin_file, slim_file.is_file())),
		cape_file.is_file().then_some(cape_file),
	)
}

/// Forgets an account's kept images.
pub fn forget(uuid: &str) {
	let (skin_file, slim_file, cape_file) = files(uuid);
	for file in [skin_file, slim_file, cape_file] {
		let _ = std::fs::remove_file(file);
	}
}

/// The face shown beside the account, from the skin last kept.
pub fn kept_skin(uuid: &str) -> Option<(String, bool)> {
	let (skin_file, slim_file, _) = files(uuid);
	let png = std::fs::read(skin_file).ok()?;
	Some((data_url(&png), slim_file.is_file()))
}

/// The profile Minecraft services answer with, or what they said was wrong; `what` names the request in the error.
async fn answer(response: reqwest::Response, what: &str) -> Result<Value> {
	let status = response.status();
	let value: Value = response.json().await.unwrap_or(Value::Null);
	if !status.is_success() {
		let said = value["errorMessage"]
			.as_str()
			.or_else(|| value["error"].as_str())
			.unwrap_or_default();
		bail!("{what}: HTTP {status} {said}");
	}
	Ok(value)
}

/// Fetches the images a profile answer names, keeps the worn ones as files and gives the whole
/// wardrobe.
async fn dress(uuid: &str, profile: &Value) -> Result<Wardrobe> {
	let worn = read(profile);
	let skin = match &worn.skin {
		Some((url, slim)) => Some((image(url).await.context("the skin")?, *slim)),
		None => None,
	};
	if let Some((png, _)) = &skin {
		if !is_png(png, 64, 64) && !is_png(png, 64, 32) {
			bail!("the skin Mojang sent is not a skin");
		}
	}
	let mut capes = vec![];
	let mut worn_cape = None;
	for (id, name, active, url) in &worn.capes {
		// a cape whose picture cannot be had is still one the account may wear
		let png = image(url).await.ok().filter(|png| is_png(png, 64, 32));
		if *active {
			worn_cape.clone_from(&png);
		}
		capes.push(Cape {
			id: id.clone(),
			name: name.clone(),
			worn: *active,
			image: png.as_deref().map(data_url),
		});
	}
	// the mod takes 64x64 skins only: an old 64x32 one is shown here but not handed over
	let modern = skin.as_ref().filter(|(png, _)| is_png(png, 64, 64));
	keep(uuid, modern.map(|(png, slim)| (png.as_slice(), *slim)), worn_cape.as_deref())?;
	Ok(Wardrobe {
		skin: skin.as_ref().map(|(png, _)| data_url(png)),
		slim_arms: skin.is_some_and(|(_, slim)| slim),
		capes,
	})
}

/// What the account wears and owns now.
pub async fn fetch(uuid: &str, token: &str) -> Result<Wardrobe> {
	let response = net::client().get(PROFILE).bearer_auth(token).send().await?;
	dress(uuid, &answer(response, "the profile").await?).await
}

/// The body of a skin upload: a form of two parts, the arms and the image.
fn skin_form(boundary: &str, png: &[u8], slim: bool) -> Vec<u8> {
	let mut body = vec![];
	body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n").as_bytes());
	body.extend_from_slice(if slim { b"slim" } else { b"classic" });
	body.extend_from_slice(
		format!(
			"\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n"
		)
		.as_bytes(),
	);
	body.extend_from_slice(png);
	body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
	body
}

/// Puts a new skin on the account: a 64x64 (or old 64x32) PNG and the arms it was drawn for.
pub async fn set_skin(uuid: &str, token: &str, png: &[u8], slim: bool) -> Result<Wardrobe> {
	if !is_png(png, 64, 64) && !is_png(png, 64, 32) {
		bail!("a skin is a 64x64 (or 64x32) PNG");
	}
	if png.len() > 24 * 1024 {
		bail!("the skin file is too large");
	}
	let boundary = format!("mistinn{:032x}", uuid::Uuid::new_v4().as_u128());
	let response = net::client()
		.post(format!("{PROFILE}/skins"))
		.bearer_auth(token)
		.header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
		.body(skin_form(&boundary, png, slim))
		.send()
		.await?;
	dress(uuid, &answer(response, "the skin").await?).await
}

/// Goes back to the account's default skin.
pub async fn reset_skin(uuid: &str, token: &str) -> Result<Wardrobe> {
	let response = net::client()
		.delete(format!("{PROFILE}/skins/active"))
		.bearer_auth(token)
		.send()
		.await?;
	dress(uuid, &answer(response, "the skin").await?).await
}

/// Wears one of the account's capes, or none.
pub async fn set_cape(uuid: &str, token: &str, cape: Option<&str>) -> Result<Wardrobe> {
	let url = format!("{PROFILE}/capes/active");
	let request = match cape {
		Some(id) => {
			if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
				return Err(anyhow!("that is not one of the account's capes"));
			}
			net::client().put(url).json(&serde_json::json!({ "capeId": id }))
		}
		None => net::client().delete(url),
	};
	let response = request.bearer_auth(token).send().await?;
	dress(uuid, &answer(response, "the cape").await?).await
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn the_worn_skin_and_the_capes_are_read_from_a_profile() {
		let profile = json!({
			"id": "0123", "name": "Hunter",
			"skins": [
				{ "id": "a", "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/old", "variant": "CLASSIC" },
				{ "id": "b", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/worn", "variant": "SLIM" }
			],
			"capes": [
				{ "id": "c1", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/cape1", "alias": "Migrator" },
				{ "id": "c2", "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/cape2", "alias": "Vanilla" },
				{ "state": "INACTIVE" }
			]
		});
		let worn = read(&profile);
		assert_eq!(worn.skin, Some(("http://textures.minecraft.net/texture/worn".to_string(), true)));
		assert_eq!(worn.capes.len(), 2);
		assert_eq!(
			worn.capes[0],
			(
				"c1".into(),
				"Migrator".into(),
				true,
				"http://textures.minecraft.net/texture/cape1".into()
			)
		);
		assert!(!worn.capes[1].2);
		assert_eq!(read(&json!({ "id": "0123" })), Worn { skin: None, capes: vec![] });
	}

	#[test]
	fn textures_come_from_mojang_over_https_only() {
		assert_eq!(
			texture_url("http://textures.minecraft.net/texture/ab").unwrap(),
			"https://textures.minecraft.net/texture/ab"
		);
		assert!(texture_url("https://textures.minecraft.net/texture/ab").is_ok());
		assert!(texture_url("https://example.com/texture/ab").is_err());
		assert!(texture_url("https://textures.minecraft.net.example.com/ab").is_err());
	}

	#[test]
	fn a_skin_upload_is_a_form_of_the_arms_and_the_image() {
		let body = skin_form("edge", &[1, 2, 3], true);
		let text = String::from_utf8_lossy(&body);
		assert!(text.starts_with("--edge\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\nslim\r\n--edge\r\n"));
		assert!(text.contains("name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n"));
		assert!(body.ends_with(b"\x01\x02\x03\r\n--edge--\r\n"));
		assert!(String::from_utf8_lossy(&skin_form("edge", &[], false)).contains("\r\n\r\nclassic\r\n"));
	}

	#[test]
	fn images_are_told_by_their_header() {
		let mut png = vec![
			0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', 0, 0, 0, 13, b'I', b'H', b'D', b'R',
		];
		png.extend_from_slice(&64u32.to_be_bytes());
		png.extend_from_slice(&32u32.to_be_bytes());
		assert!(is_png(&png, 64, 32));
		assert!(!is_png(&png, 64, 64));
		assert!(!is_png(&png[..20], 64, 32));
	}
}

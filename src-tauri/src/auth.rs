//! Accounts. Microsoft sign-in uses the device code flow (the player signs in on Microsoft's own
//! page, the launcher never sees a password), then Xbox Live, XSTS and Minecraft services, as
//! documented by the community at minecraft.wiki ("Microsoft Authentication Scheme").
//!
//! Microsoft sign-in needs an Azure application ID that Microsoft has approved for the Minecraft
//! API. A released build carries the launcher's own, given to the compiler as `MISTINN_MSA_CLIENT_ID`
//! and kept out of the sources: a build made from a fork has none, and signs in with whatever its
//! owner puts in launcher.json ("`msa_client_id`"), which is read first. Offline accounts work
//! without either.
//!
//! Saved tokens are encrypted with Windows DPAPI, so they only open for the same Windows user.

use crate::net;
use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Who a signed-in player was before they had an account here: the offline account they played
/// under. Worlds keep a player's things under an id, so the 霧宿 mod is told this one and the
/// worlds go on knowing them by it; nobody is shown it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Earlier {
	pub name: String,
	pub uuid: String,
}

/// A saved account: a Microsoft one with its tokens, or an offline one with a name and a made-up
/// UUID.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Account {
	Microsoft {
		name: String,
		uuid: String,
		access_token: String,
		refresh_token: String,
		expires_at: u64,
		/// The offline account this one carries on from, if any; absent in files from before 0.2.1.
		#[serde(default)]
		earlier: Option<Earlier>,
	},
	Offline {
		name: String,
		uuid: String,
	},
}

impl Account {
	/// The player name the game is started with.
	pub fn name(&self) -> &str {
		match self {
			Account::Microsoft { name, .. } | Account::Offline { name, .. } => name,
		}
	}

	/// Who this account was before, if it carries on from an offline account.
	pub fn earlier(&self) -> Option<&Earlier> {
		match self {
			Account::Microsoft { earlier, .. } => earlier.as_ref(),
			Account::Offline { .. } => None,
		}
	}

	/// This account, carrying on from whoever `before` carried on from: a renewed sign-in is the
	/// same player.
	#[must_use]
	pub fn carrying_on(mut self, before: &Account) -> Account {
		if let (Account::Microsoft { earlier, .. }, Some(kept)) = (&mut self, before.earlier()) {
			*earlier = Some(kept.clone());
		}
		self
	}

	/// This account, carrying on from the offline account `from` (or from nobody). Only a
	/// signed-in account carries on from anyone.
	#[must_use]
	pub fn carrying_on_from(mut self, from: Option<&Account>) -> Account {
		if let Account::Microsoft { earlier, .. } = &mut self {
			*earlier = match from {
				Some(Account::Offline { name, uuid }) => Some(Earlier {
					name: name.clone(),
					uuid: uuid.clone(),
				}),
				_ => None,
			};
		}
		self
	}
}

/// The launcher's own settings, read from `launcher.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LauncherConfig {
	#[serde(default)]
	pub msa_client_id: String,
}

/// The Azure application this build signs in with, when it was built with one.
const BUILT_IN_CLIENT_ID: Option<&str> = option_env!("MISTINN_MSA_CLIENT_ID");

/// The Azure application to sign in with: launcher.json's when it names one, else the build's own;
/// empty when there is neither.
pub fn msa_client_id() -> String {
	let own = config().msa_client_id.trim().to_owned();
	if own.is_empty() {
		BUILT_IN_CLIENT_ID.unwrap_or_default().trim().to_owned()
	} else {
		own
	}
}

/// Reads `launcher.json`; a missing or broken file gives the defaults.
pub fn config() -> LauncherConfig {
	std::fs::read_to_string(paths::config_file())
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok())
		.unwrap_or_default()
}

// ── Storage ──────────────────────────────────────────────────────────

/// The saved accounts; none when the file is missing or cannot be decrypted.
pub fn load() -> Vec<Account> {
	let Ok(bytes) = std::fs::read(paths::accounts_file()) else {
		return vec![];
	};
	let Ok(plain) = unprotect(&bytes) else { return vec![] };
	serde_json::from_slice(&plain).unwrap_or_default()
}

/// Saves the accounts, encrypted for the current Windows user.
pub fn save(accounts: &[Account]) -> Result<()> {
	std::fs::create_dir_all(paths::root())?;
	let plain = serde_json::to_vec(accounts)?;
	std::fs::write(paths::accounts_file(), protect(&plain)?)?;
	Ok(())
}

/// Encrypts `data` with DPAPI for the current Windows user.
#[cfg(windows)]
fn protect(data: &[u8]) -> Result<Vec<u8>> {
	dpapi(data, true)
}

/// Decrypts what [`protect`] wrote; it opens only for the same Windows user.
#[cfg(windows)]
fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
	dpapi(data, false)
}

/// Runs DPAPI over `data` one way or the other and copies the result out of the buffer Windows
/// allocated, which is freed before returning.
#[cfg(windows)]
#[allow(unsafe_code)]
fn dpapi(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
	use windows::Win32::Foundation::{LocalFree, HLOCAL};
	use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};
	let input = CRYPT_INTEGER_BLOB {
		cbData: u32::try_from(data.len())?,
		pbData: data.as_ptr().cast_mut(),
	};
	let mut output = CRYPT_INTEGER_BLOB::default();
	if encrypt {
		// SAFETY: `input` describes `data`, which outlives the call and is only read; `output` is
		// written by Windows and the launcher's to free afterwards
		unsafe { CryptProtectData(&raw const input, None, None, None, None, 0, &raw mut output)? };
	} else {
		// SAFETY: as above
		unsafe { CryptUnprotectData(&raw const input, None, None, None, None, 0, &raw mut output)? };
	}
	let bytes = if output.pbData.is_null() {
		Vec::new()
	} else {
		// SAFETY: on success Windows hands back `cbData` initialised bytes at `pbData`, valid until freed below
		unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec()
	};
	if !output.pbData.is_null() {
		// SAFETY: `pbData` was allocated by Windows with LocalAlloc for the caller and is freed exactly once
		let _ = unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
	}
	Ok(bytes)
}

/// Accounts are only kept on Windows for now: elsewhere saving fails.
#[cfg(not(windows))]
fn protect(_: &[u8]) -> Result<Vec<u8>> {
	bail!("saving accounts is only supported on Windows for now")
}

/// Accounts are only kept on Windows for now: elsewhere there is nothing to read.
#[cfg(not(windows))]
fn unprotect(_: &[u8]) -> Result<Vec<u8>> {
	bail!("saving accounts is only supported on Windows for now")
}

/// A new offline account for `name`: 3 to 16 letters, digits or underscores.
pub fn offline(name: &str) -> Result<Account> {
	let valid = (3..=16).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
	if !valid {
		bail!("a name is 3-16 letters, digits or underscores");
	}
	Ok(Account::Offline {
		name: name.to_string(),
		uuid: uuid::Uuid::new_v4().simple().to_string(),
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	/// No network and a refused sign-in are told apart, however deep in the error the first cause lies.
	#[tokio::test]
	async fn a_refusal_is_not_a_missing_network() {
		let away = net::client().get("http://127.0.0.1:9").send().await.unwrap_err();
		assert!(unreached(&anyhow::Error::from(away).context("Xbox Live")));
		assert!(!unreached(&anyhow!("please sign in to Microsoft again")));
	}

	fn signed_in(earlier: Option<Earlier>) -> Account {
		Account::Microsoft {
			name: "Signed_In".into(),
			uuid: "0123456789abcdef0123456789abcdef".into(),
			access_token: "a".into(),
			refresh_token: "r".into(),
			expires_at: 1,
			earlier,
		}
	}

	#[test]
	fn the_sign_in_page_is_microsoft_s_own_and_never_carries_the_code() {
		let code = |page: &str, user_code: &str| DeviceCode {
			user_code: user_code.into(),
			device_code: "d".into(),
			verification_uri: page.into(),
			interval: 5,
			expires_in: 900,
		};
		// the page opens as it was handed out: a code in the address is turned away by Microsoft
		assert_eq!(
			code("https://www.microsoft.com/link", "ABCD2345").sign_in_page().as_deref(),
			Some("https://www.microsoft.com/link")
		);
		assert_eq!(
			code("https://login.microsoftonline.com/common/oauth2/deviceauth", "AB&x=1")
				.sign_in_page()
				.as_deref(),
			Some("https://login.microsoftonline.com/common/oauth2/deviceauth")
		);
		// a page that is not Microsoft's is not opened at all
		assert_eq!(code("https://example.com/link", "ABCD2345").sign_in_page(), None);
		assert_eq!(code("https://www.microsoft.com.example.com/link", "ABCD2345").sign_in_page(), None);
		assert_eq!(code("http://www.microsoft.com/link", "ABCD2345").sign_in_page(), None);
		assert_eq!(code("https://www.microsoft.com/link ?x", "ABCD2345").sign_in_page(), None);
	}

	#[test]
	fn an_account_file_from_before_0_2_1_still_reads() {
		let old = r#"[{"kind":"microsoft","name":"Signed_In","uuid":"01","access_token":"a","refresh_token":"r","expires_at":1}]"#;
		let accounts: Vec<Account> = serde_json::from_str(old).unwrap();
		assert!(accounts[0].earlier().is_none());
	}

	#[test]
	fn a_renewed_sign_in_is_still_who_it_was() {
		let offline = Account::Offline {
			name: "Old_Hunter".into(),
			uuid: "ab".into(),
		};
		let linked = signed_in(None).carrying_on_from(Some(&offline));
		assert_eq!(
			linked.earlier(),
			Some(&Earlier {
				name: "Old_Hunter".into(),
				uuid: "ab".into()
			})
		);
		let renewed = signed_in(None).carrying_on(&linked);
		assert_eq!(renewed.earlier(), linked.earlier());
		assert!(linked.carrying_on_from(None).earlier().is_none());
		// an offline account carries on from nobody, and nobody carries on from a signed-in one
		assert!(offline.clone().carrying_on_from(Some(&offline)).earlier().is_none());
		assert!(signed_in(None).carrying_on_from(Some(&signed_in(None))).earlier().is_none());
	}

	#[test]
	fn creates_offline_account_with_a_valid_name() {
		let Account::Offline { name, uuid } = offline("New_Hunter25").unwrap() else {
			panic!("expected an offline account");
		};
		assert_eq!(name, "New_Hunter25");
		assert!(uuid::Uuid::parse_str(&uuid).is_ok());
	}

	#[test]
	fn rejects_invalid_offline_names() {
		for name in ["", "ab", "seventeen_letters", "new hunter", "獵人_25"] {
			assert_eq!(
				offline(name).unwrap_err().to_string(),
				"a name is 3-16 letters, digits or underscores"
			);
		}
	}
}

// ── Microsoft sign-in ────────────────────────────────────────────────

/// What Microsoft hands out to start a device code sign-in: the code the player types, and how long
/// to wait.
#[derive(Debug, Clone, Serialize, Deserialize)]
// the field names are Microsoft's own, as its token endpoint sends and expects them
#[allow(clippy::struct_field_names)]
pub struct DeviceCode {
	pub user_code: String,
	pub device_code: String,
	pub verification_uri: String,
	pub interval: u64,
	pub expires_in: u64,
}

impl DeviceCode {
	/// Microsoft's sign-in page as it was handed out, for the player to type or paste the code
	/// into; none when it is not a page of Microsoft's own. The code is never put in the address:
	/// Microsoft turns away a sign-in that arrives with one already filled in ("the application is
	/// a first party application…"), while the same code typed on the bare page goes through.
	pub fn sign_in_page(&self) -> Option<String> {
		let page = self.verification_uri.as_str();
		let rest = page.strip_prefix("https://")?;
		let host = rest.split(['/', '?', '#']).next()?;
		let ours = ["www.microsoft.com", "microsoft.com", "login.live.com", "login.microsoftonline.com"];
		(ours.contains(&host) && !page.contains(char::is_whitespace)).then(|| page.to_string())
	}
}

/// The Azure application ID Microsoft sign-in runs under, or why sign-in is not available.
fn client_id() -> Result<String> {
	let id = msa_client_id();
	if id.is_empty() {
		bail!("Microsoft sign-in is not set up in this build: it was made without an Azure application ID");
	}
	Ok(id)
}

/// Asks Microsoft for a device code; the player enters it on Microsoft's own page.
pub async fn start_device_code() -> Result<DeviceCode> {
	let response: Value = net::client()
		.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
		.form(&[("client_id", client_id()?.as_str()), ("scope", "XboxLive.signin offline_access")])
		.send()
		.await?
		.json()
		.await?;
	serde_json::from_value(response).context("device code response")
}

/// Polls until the player finishes signing in on Microsoft's page, then signs in to Minecraft.
pub async fn finish_device_code(code: &DeviceCode) -> Result<Account> {
	let id = client_id()?;
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(code.expires_in);
	loop {
		tokio::time::sleep(std::time::Duration::from_secs(code.interval.max(2))).await;
		if std::time::Instant::now() > deadline {
			bail!("the sign-in code expired");
		}
		let response: Value = net::client()
			.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
			.form(&[
				("client_id", id.as_str()),
				("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
				("device_code", code.device_code.as_str()),
			])
			.send()
			.await?
			.json()
			.await?;
		match response.get("error").and_then(|e| e.as_str()) {
			Some("authorization_pending" | "slow_down") => {}
			Some(other) => bail!("Microsoft sign-in failed: {other}"),
			None => {
				let access = response["access_token"].as_str().context("access token")?;
				let refresh = response["refresh_token"].as_str().unwrap_or_default();
				return minecraft_login(access, refresh).await;
			}
		}
	}
}

/// Renews a Microsoft account's Minecraft token with its saved refresh token.
pub async fn refresh(account: &Account) -> Result<Account> {
	let Account::Microsoft { refresh_token, .. } = account else {
		return Ok(account.clone());
	};
	let response: Value = net::client()
		.post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
		.form(&[
			("client_id", client_id()?.as_str()),
			("grant_type", "refresh_token"),
			("refresh_token", refresh_token.as_str()),
			("scope", "XboxLive.signin offline_access"),
		])
		.send()
		.await?
		.json()
		.await?;
	let access = response["access_token"]
		.as_str()
		.ok_or_else(|| anyhow!("please sign in to Microsoft again"))?;
	let refresh = response["refresh_token"].as_str().unwrap_or(refresh_token);
	Ok(minecraft_login(access, refresh).await?.carrying_on(account))
}

/// Renews an account for a start; `None` when nobody could be reached. The account then plays as it was last signed
/// in: the player's own worlds need no sign-in, only joining somebody else does.
pub async fn for_start(account: &Account) -> Result<Option<Account>> {
	match refresh(account).await {
		Err(e) if unreached(&e) => Ok(None),
		renewed => renewed.map(Some),
	}
}

/// Whether a request failed for want of a network, rather than by what the service answered.
fn unreached(error: &anyhow::Error) -> bool {
	error
		.chain()
		.filter_map(|cause| cause.downcast_ref::<reqwest::Error>())
		.any(|e| e.is_connect() || e.is_timeout())
}

async fn post_json(url: &str, body: Value) -> Result<Value> {
	let response = net::client()
		.post(url)
		.header("Accept", "application/json")
		.json(&body)
		.send()
		.await?;
	let status = response.status();
	let value: Value = response.json().await.unwrap_or(Value::Null);
	if !status.is_success() {
		if url.contains("xsts") {
			if let Some(code) = value.get("XErr").and_then(serde_json::Value::as_u64) {
				bail!("Xbox Live refused the sign-in (XErr {code}): the account may need an Xbox profile or parental consent");
			}
		}
		bail!("{url}: HTTP {status}");
	}
	Ok(value)
}

async fn minecraft_login(ms_access: &str, refresh: &str) -> Result<Account> {
	let xbl = post_json(
		"https://user.auth.xboxlive.com/user/authenticate",
		json!({
			"Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}") },
			"RelyingParty": "http://auth.xboxlive.com",
			"TokenType": "JWT"
		}),
	)
	.await?;
	let xbl_token = xbl["Token"].as_str().context("Xbox Live token")?;
	let xsts = post_json(
		"https://xsts.auth.xboxlive.com/xsts/authorize",
		json!({
			"Properties": { "SandboxId": "RETAIL", "UserTokens": [xbl_token] },
			"RelyingParty": "rp://api.minecraftservices.com/",
			"TokenType": "JWT"
		}),
	)
	.await?;
	let xsts_token = xsts["Token"].as_str().context("XSTS token")?;
	let uhs = xsts
		.pointer("/DisplayClaims/xui/0/uhs")
		.and_then(|u| u.as_str())
		.context("user hash")?;
	let mc = post_json(
		"https://api.minecraftservices.com/authentication/login_with_xbox",
		json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }),
	)
	.await
	.context("a 403 here means the launcher's Azure app is not yet approved for Minecraft")?;
	let token = mc["access_token"].as_str().context("Minecraft token")?.to_string();
	let expires_in = mc["expires_in"].as_u64().unwrap_or(86400);
	let profile = net::client()
		.get("https://api.minecraftservices.com/minecraft/profile")
		.bearer_auth(&token)
		.send()
		.await?;
	if profile.status().as_u16() == 404 {
		bail!("this Microsoft account does not own Minecraft: Java Edition");
	}
	let profile: Value = profile.json().await?;
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |d| d.as_secs());
	Ok(Account::Microsoft {
		name: profile["name"].as_str().unwrap_or_default().to_string(),
		uuid: profile["id"].as_str().unwrap_or_default().to_string(),
		access_token: token,
		refresh_token: refresh.to_string(),
		expires_at: now + expires_in,
		earlier: None,
	})
}

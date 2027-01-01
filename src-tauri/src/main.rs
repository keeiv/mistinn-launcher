//! 霧宿啟動器 (Mistinn Launcher): starts Minecraft ready for 霧宿：追放, with a performance pack
//! and settings fitted to the player's computer.
// Tauri hands a command its state and arguments by value: that is how it calls them
#![allow(clippy::needless_pass_by_value)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod backup;
mod bundled;
mod fabric;
mod gate;
mod hardware;
mod invite;
mod java;
mod kept;
mod launch;
mod library;
mod modupdate;
mod mojang;
mod neoforge;
mod net;
mod news;
mod pack;
mod patch;
mod paths;
mod playtime;
mod presets;
mod report;
mod settings;
mod shots;
mod skin;
mod update;
mod verified;
mod wardrobe;
mod worlds;

use auth::Account;
use presets::Preset;
use serde::Serialize;
use settings::Advanced;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// What the window's commands share: the hardware found at start, the accounts, and whether a
/// launch is under way.
struct AppState {
	hardware: hardware::Hardware,
	accounts: Mutex<Vec<Account>>,
	launching: Mutex<bool>,
	/// The newer launcher found at start, if any.
	update: Mutex<Option<update::Available>>,
	/// The last game's output, its newest lines, for a problem report.
	output: Mutex<VecDeque<String>>,
	/// How the last game ended, for a problem report.
	last_exit: Mutex<Option<String>>,
	/// The crash report the last game left, if it crashed.
	last_crash: Mutex<Option<PathBuf>>,
}

/// How many lines of the last game's output are kept for a problem report.
const OUTPUT_LINES: usize = 4000;

/// An account as the window shows it, without its tokens.
#[derive(Serialize)]
struct AccountView {
	name: String,
	kind: &'static str,
	/// The account's skin, as a PNG data URL for the preview: an offline account's own, or the one
	/// a signed-in account was last seen wearing; none for the default.
	skin: Option<String>,
	slim_arms: bool,
	/// The offline account a signed-in one carries on from, by name.
	earlier: Option<String>,
}

/// Everything the window needs when it opens.
#[derive(Serialize)]
struct StateView {
	hardware: hardware::Hardware,
	recommended: Preset,
	presets: Vec<presets::Settings>,
	accounts: Vec<AccountView>,
	microsoft_ready: bool,
	/// Whether an offline account may be added: after one sign-in, or with an account already here.
	offline_open: bool,
	mistinn_version: &'static str,
	launcher_version: &'static str,
	/// The 霧宿 mod version the gilded edition plays: a newer release's when one was fetched.
	mod_version: String,
	/// The 霧宿：森語 version fetched last, or 0.0.0 when there is none yet.
	woodland_version: String,
	advanced: Advanced,
	/// The most memory the advanced settings accept on this computer.
	max_memory_mb: u64,
}

/// The accounts as the window shows them.
fn account_views(accounts: &[Account]) -> Vec<AccountView> {
	accounts
		.iter()
		.map(|a| {
			if let Account::Microsoft { uuid, .. } = a {
				let kept = wardrobe::kept_skin(uuid);
				return AccountView {
					name: a.name().to_string(),
					kind: "microsoft",
					slim_arms: kept.as_ref().is_some_and(|(_, slim)| *slim),
					skin: kept.map(|(image, _)| image),
					earlier: a.earlier().map(|e| e.name.clone()),
				};
			}
			let skin = match a {
				Account::Offline { uuid, .. } => skin::load(uuid),
				Account::Microsoft { .. } => None,
			};
			AccountView {
				earlier: None,
				name: a.name().to_string(),
				kind: match a {
					Account::Microsoft { .. } => "microsoft",
					Account::Offline { .. } => "offline",
				},
				slim_arms: skin.as_ref().is_some_and(|s| s.slim_arms),
				skin: skin.map(|s| {
					use base64::Engine;
					format!(
						"data:image/png;base64,{}",
						base64::engine::general_purpose::STANDARD.encode(if s.slim_arms { &s.slim } else { &s.wide })
					)
				}),
			}
		})
		.collect()
}

/// Sets an offline account's skin: the wide-armed and slim-armed versions (64x64 PNGs, made in
/// the window from the player's image) and which arms it was drawn for.
#[tauri::command]
fn set_skin(
	app: tauri::State<'_, AppState>,
	index: usize,
	wide: Vec<u8>,
	slim: Vec<u8>,
	slim_arms: bool,
) -> Result<Vec<AccountView>, String> {
	let accounts = app.accounts.lock().unwrap();
	match accounts.get(index) {
		Some(Account::Offline { uuid, .. }) => skin::save(uuid, &skin::Skin { wide, slim, slim_arms }).map_err(|e| format!("{e:#}"))?,
		_ => return Err("only an offline account takes a skin from here".into()),
	}
	Ok(account_views(&accounts))
}

/// Goes back to the default skin.
#[tauri::command]
fn clear_skin(app: tauri::State<'_, AppState>, index: usize) -> Result<Vec<AccountView>, String> {
	let accounts = app.accounts.lock().unwrap();
	if let Some(Account::Offline { uuid, .. }) = accounts.get(index) {
		skin::remove(uuid).map_err(|e| format!("{e:#}"))?;
	}
	Ok(account_views(&accounts))
}

/// Everything the window needs when it opens: hardware, the three ways to play, accounts and
/// versions.
#[tauri::command]
fn state(app: tauri::State<'_, AppState>) -> StateView {
	let hw = app.hardware.clone();
	// taken once: the lock does not open twice for the same hand
	let accounts = app.accounts.lock().unwrap();
	StateView {
		recommended: presets::recommended(&hw),
		presets: [Preset::Smooth, Preset::Normal, Preset::Ultra]
			.iter()
			.map(|p| presets::settings(*p, &hw))
			.collect(),
		hardware: hw,
		offline_open: offline_open(&accounts),
		accounts: account_views(&accounts),
		microsoft_ready: !auth::msa_client_id().is_empty(),
		mistinn_version: launch::MISTINN_VERSION,
		launcher_version: env!("CARGO_PKG_VERSION"),
		mod_version: modupdate::version(launch::Edition::Gilded),
		woodland_version: modupdate::version(launch::Edition::Woodland),
		advanced: settings::load(),
		max_memory_mb: settings::max_memory_mb(app.hardware.ram_mb),
	}
}

/// Checks and saves the advanced settings, and returns them as saved.
#[tauri::command]
fn save_advanced(app: tauri::State<'_, AppState>, advanced: Advanced) -> Result<Advanced, String> {
	let advanced = settings::validate(advanced, app.hardware.ram_mb)?;
	settings::save(&advanced).map_err(|e| format!("{e:#}"))?;
	Ok(advanced)
}

/// Release versions, newest first, for the version picker.
#[tauri::command]
async fn versions() -> Result<Vec<String>, String> {
	let list = mojang::manifest().await.map_err(|e| format!("{e:#}"))?;
	Ok(list.into_iter().filter(|v| v.kind == "release").map(|v| v.id).collect())
}

/// Whether an offline account may be added on this computer (see [`gate`]).
fn offline_open(accounts: &[Account]) -> bool {
	gate::open(&paths::offline_mark(), accounts, !auth::msa_client_id().is_empty())
}

/// Adds an offline account (or moves it to the top) and saves the list. A computer that has never
/// signed in, and has no account from before, is told to sign in first.
#[tauri::command]
fn add_offline(app: tauri::State<'_, AppState>, name: String) -> Result<Vec<AccountView>, String> {
	let mut accounts = app.accounts.lock().unwrap();
	if !offline_open(&accounts) {
		return Err("離線帳號需要先用微軟帳號登入過一次。".into());
	}
	let account = auth::offline(&name).map_err(|e| format!("{e:#}"))?;
	// a signed-in account of the same name is somebody else, and stays
	accounts.retain(|a| !(matches!(a, Account::Offline { .. }) && a.name() == account.name()));
	accounts.insert(0, account);
	auth::save(&accounts).map_err(|e| format!("{e:#}"))?;
	Ok(account_views(&accounts))
}

/// Removes an account, and an offline account's skin with it.
#[tauri::command]
fn remove_account(app: tauri::State<'_, AppState>, index: usize) -> Result<Vec<AccountView>, String> {
	let mut accounts = app.accounts.lock().unwrap();
	if index < accounts.len() {
		match accounts.remove(index) {
			Account::Offline { uuid, .. } => {
				let _ = skin::remove(&uuid);
			}
			Account::Microsoft { uuid, .. } => wardrobe::forget(&uuid),
		}
		auth::save(&accounts).map_err(|e| format!("{e:#}"))?;
	}
	Ok(account_views(&accounts))
}

/// Starts a Microsoft sign-in and returns the code the player enters.
#[tauri::command]
async fn microsoft_start() -> Result<auth::DeviceCode, String> {
	auth::start_device_code().await.map_err(|e| format!("{e:#}"))
}

/// Opens Microsoft's sign-in page in the player's browser, for the code to be typed or pasted into.
#[tauri::command]
fn microsoft_open(code: auth::DeviceCode) -> Result<(), String> {
	let page = code.sign_in_page().ok_or("this is not a sign-in page of Microsoft's")?;
	// handed to the browser as one argument, with no shell in between to read the page's address
	let mut open = if cfg!(windows) {
		let mut open = std::process::Command::new("rundll32");
		open.arg("url.dll,FileProtocolHandler");
		open
	} else if cfg!(target_os = "macos") {
		std::process::Command::new("open")
	} else {
		std::process::Command::new("xdg-open")
	};
	open.arg(page).spawn().map_err(|e| e.to_string())?;
	Ok(())
}

/// Finishes a Microsoft sign-in, saves the account and returns the list.
#[tauri::command]
async fn microsoft_finish(app: tauri::AppHandle, code: auth::DeviceCode) -> Result<Vec<AccountView>, String> {
	let account = auth::finish_device_code(&code).await.map_err(|e| format!("{e:#}"))?;
	let state = app.state::<AppState>();
	let mut accounts = state.accounts.lock().unwrap();
	// one sign-in is all an offline account asks for, and it is remembered past this account
	let _ = gate::remember(&paths::offline_mark());
	// signing in again is the same player; signing in for the first time carries on from the
	// offline account they played under, when there is exactly one to carry on from
	let before = accounts
		.iter()
		.find(|a| matches!(a, Account::Microsoft { .. }) && a.name() == account.name());
	let account = if let Some(before) = before {
		account.carrying_on(before)
	} else {
		let mut offline = accounts.iter().filter(|a| matches!(a, Account::Offline { .. }));
		match (offline.next(), offline.next()) {
			(Some(only), None) => account.carrying_on_from(Some(only)),
			_ => account,
		}
	};
	accounts.retain(|a| !(matches!(a, Account::Microsoft { .. }) && a.name() == account.name()));
	accounts.insert(0, account);
	auth::save(&accounts).map_err(|e| format!("{e:#}"))?;
	Ok(account_views(&accounts))
}

/// Says which offline account a signed-in one carries on from (`from`, an index), or nobody: the
/// worlds of the 霧宿 mod go on knowing the player by that account.
#[tauri::command]
fn carry_on(app: tauri::State<'_, AppState>, index: usize, from: Option<usize>) -> Result<Vec<AccountView>, String> {
	let mut accounts = app.accounts.lock().unwrap();
	let before = match from {
		Some(i) => Some(
			accounts
				.get(i)
				.filter(|a| matches!(a, Account::Offline { .. }))
				.cloned()
				.ok_or("that is not an offline account")?,
		),
		None => None,
	};
	match accounts.get(index) {
		Some(account @ Account::Microsoft { .. }) => {
			let linked = account.clone().carrying_on_from(before.as_ref());
			accounts[index] = linked;
		}
		_ => return Err("only a signed-in account carries on from another".into()),
	}
	auth::save(&accounts).map_err(|e| format!("{e:#}"))?;
	Ok(account_views(&accounts))
}

/// A signed-in account with a token that still works, renewing and saving it when it is about to
/// run out.
async fn signed_in(app: &tauri::AppHandle, index: usize) -> Result<(String, String), String> {
	let state = app.state::<AppState>();
	let account = state
		.accounts
		.lock()
		.unwrap()
		.get(index)
		.cloned()
		.ok_or("choose an account first")?;
	let Account::Microsoft { expires_at, .. } = &account else {
		return Err("sign in to a Microsoft account first".into());
	};
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |d| d.as_secs());
	let account = if *expires_at <= now + 120 {
		let renewed = auth::refresh(&account).await.map_err(|e| format!("{e:#}"))?;
		let mut accounts = state.accounts.lock().unwrap();
		if let Some(slot) = accounts.get_mut(index).filter(|a| a.name() == account.name()) {
			*slot = renewed.clone();
		}
		let _ = auth::save(&accounts);
		renewed
	} else {
		account
	};
	match account {
		Account::Microsoft { uuid, access_token, .. } => Ok((uuid, access_token)),
		Account::Offline { .. } => Err("sign in to a Microsoft account first".into()),
	}
}

/// What a signed-in account wears and owns: its skin and its capes.
#[tauri::command]
async fn wardrobe(app: tauri::AppHandle, index: usize) -> Result<wardrobe::Wardrobe, String> {
	let (uuid, token) = signed_in(&app, index).await?;
	wardrobe::fetch(&uuid, &token).await.map_err(|e| format!("{e:#}"))
}

/// Puts a new skin on a signed-in account (a PNG, and whether it was drawn for slim arms), or
/// goes back to the default one when there is no image.
#[tauri::command]
async fn wear_skin(app: tauri::AppHandle, index: usize, image: Option<Vec<u8>>, slim_arms: bool) -> Result<wardrobe::Wardrobe, String> {
	let (uuid, token) = signed_in(&app, index).await?;
	match image {
		Some(png) => wardrobe::set_skin(&uuid, &token, &png, slim_arms).await,
		None => wardrobe::reset_skin(&uuid, &token).await,
	}
	.map_err(|e| format!("{e:#}"))
}

/// Wears one of a signed-in account's capes, or none.
#[tauri::command]
async fn wear_cape(app: tauri::AppHandle, index: usize, cape: Option<String>) -> Result<wardrobe::Wardrobe, String> {
	let (uuid, token) = signed_in(&app, index).await?;
	wardrobe::set_cape(&uuid, &token, cape.as_deref())
		.await
		.map_err(|e| format!("{e:#}"))
}

/// The accounts as they stand now: a signed-in account's face changes with its wardrobe.
#[tauri::command]
fn list_accounts(app: tauri::State<'_, AppState>) -> Vec<AccountView> {
	account_views(&app.accounts.lock().unwrap())
}

/// Writes out the mod built into the launcher and returns where it is.
fn bundled_mods() -> Result<Vec<PathBuf>, String> {
	let jar = bundled::extract(&paths::root().join("bundled")).map_err(|e| format!("cannot unpack the 霧宿 mod: {e:#}"))?;
	Ok(vec![jar])
}

/// The 霧宿 mod version built into this launcher.
const MOD_VERSION: &str = env!("MISTINN_MOD_VERSION");
/// Where a frostsilver world is turned into a gilded one, in the browser.
const CONVERTER: &str = "https://hydrogen.shizune.life/convert";

/// What the window shows about a pasted invite.
#[derive(Serialize)]
struct InviteView {
	address: String,
	relay: bool,
	version: String,
	ours: String,
}

/// Reads an invite for the window: where the room is and whether this launcher's mod matches.
#[tauri::command]
fn check_invite(code: String) -> Result<InviteView, String> {
	let invite = invite::parse(&code).ok_or("這不是完整的邀請碼，請跟房主再複製一次。")?;
	Ok(InviteView {
		address: invite.address(),
		relay: invite.relay(),
		version: invite.version.clone(),
		ours: modupdate::version(launch::Edition::Gilded),
	})
}

/// How a game ended, as the window shows it.
#[derive(Serialize)]
struct PlayOutcome {
	/// Whether it went wrong: the game did not close normally, or left a crash report.
	crashed: bool,
	code: Option<i32>,
	/// The file name of the crash report it left, if any.
	crash_report: Option<String>,
	/// How long it ran, in seconds.
	seconds: u64,
	/// The last lines it printed, to show with a crash.
	tail: Vec<String>,
}

/// Prepares and starts the game and waits for it to close; only one launch at a time. With an
/// invite, the 霧宿 version starts and goes straight into the friend's room.
#[tauri::command]
async fn play(
	app: tauri::AppHandle,
	version: String,
	preset: Preset,
	account: usize,
	invite: Option<String>,
	edition: Option<launch::Edition>,
	world: Option<String>,
) -> Result<PlayOutcome, String> {
	let edition = edition.unwrap_or_default();
	if edition == launch::Edition::Frostsilver {
		return Err("霧宿：追放-霜銀已經停止支援，啟動器不再提供這一版。你的世界還在，可以用存檔轉換轉成鎏金再玩。".into());
	}
	if edition == launch::Edition::Woodland && invite.is_some() {
		return Err("邀請碼是《霧宿：追放》的。要加入森語的朋友，請在遊戲裡的多人遊戲輸入位址。".into());
	}
	let invite = match invite.as_deref() {
		Some(code) => {
			let found = invite::parse(code).ok_or("這不是完整的邀請碼，請跟房主再複製一次。")?;
			// the host may already play a release this launcher has not fetched yet
			if found.version != modupdate::version(edition) {
				modupdate::refresh(edition, |_| {}).await;
			}
			let ours = modupdate::version(edition);
			if found.version != ours {
				return Err(format!(
					"房主用的是霧宿 {}，這個啟動器目前用的是 {ours}。兩邊要同一個版本才能一起玩。",
					found.version
				));
			}
			Some(found)
		}
		None => None,
	};
	let version = if invite.is_some() {
		launch::MISTINN_VERSION.to_string()
	} else {
		version
	};
	let state = app.state::<AppState>();
	{
		let mut busy = state.launching.lock().unwrap();
		if *busy {
			return Err("the game is already starting".into());
		}
		*busy = true;
	}
	state.output.lock().unwrap().clear();
	*state.last_crash.lock().unwrap() = None;
	let result = async {
		let chosen = state
			.accounts
			.lock()
			.unwrap()
			.get(account)
			.cloned()
			.ok_or("choose an account first")?;
		let sign_in_app = app.clone();
		let sign_in = async {
			if !matches!(chosen, Account::Microsoft { .. }) {
				return Ok(chosen);
			}
			let Some(chosen) = auth::for_start(&chosen).await? else {
				let line = "[launcher] the sign-in could not be reached: playing as last signed in";
				let _ = sign_in_app.emit("game-log", line);
				return Ok(chosen);
			};
			{
				let mut accounts = state.accounts.lock().unwrap();
				if let Some(slot) = accounts.get_mut(account) {
					*slot = chosen.clone();
				}
				let _ = auth::save(&accounts);
			}
			// what the account wears now, for the mod to show in rooms; an old picture does if Mojang is away
			if let Account::Microsoft { uuid, access_token, .. } = &chosen {
				let _ = wardrobe::fetch(uuid, access_token).await;
			}
			Ok(chosen)
		};
		let request = launch::Request {
			version,
			edition,
			preset,
			bundled: bundled_mods()?,
			mod_updates: true,
			invite,
			world,
			advanced: settings::load(),
		};
		let progress_app = app.clone();
		let log_app = app.clone();
		let outcome = launch::run(
			request,
			sign_in,
			&state.hardware,
			move |p| {
				let _ = progress_app.emit("progress", p);
			},
			move |line: String| {
				{
					let state = log_app.state::<AppState>();
					let mut output = state.output.lock().unwrap();
					if output.len() >= OUTPUT_LINES {
						output.pop_front();
					}
					output.push_back(line.clone());
				}
				loading(&log_app, &line);
				let _ = log_app.emit("game-log", line);
			},
		)
		.await
		.map_err(|e| format!("{e:#}"))?;
		let crashed = !outcome.success || outcome.crash_report.is_some();
		*state.last_exit.lock().unwrap() = Some(format!(
			"exit code {:?} after {} s{}",
			outcome.code,
			outcome.seconds,
			if crashed { ", crashed" } else { "" }
		));
		state.last_crash.lock().unwrap().clone_from(&outcome.crash_report);
		let output = state.output.lock().unwrap();
		Ok(PlayOutcome {
			crashed,
			code: outcome.code,
			crash_report: outcome
				.crash_report
				.as_ref()
				.and_then(|p| p.file_name())
				.map(|n| n.to_string_lossy().into_owned()),
			seconds: outcome.seconds,
			tail: if crashed {
				output.iter().skip(output.len().saturating_sub(12)).cloned().collect()
			} else {
				vec![]
			},
		})
	}
	.await;
	*state.launching.lock().unwrap() = false;
	come_back(&app);
	result
}

/// Reads Rust Anchor Kit's word on the game's loading from a line of its output: the share loaded goes to the window as
/// progress, and once the game is ready the launcher's window steps aside (it comes back when the game closes).
fn loading(app: &tauri::AppHandle, line: &str) {
	if let Some(rest) = line.split("[anchorkit] loading ").nth(1) {
		let share: usize = rest
			.chars()
			.take_while(char::is_ascii_digit)
			.collect::<String>()
			.parse()
			.unwrap_or(0);
		let _ = app.emit(
			"progress",
			launch::Progress {
				stage: "loading".into(),
				done: share.min(100),
				total: 100,
			},
		);
	} else if line.contains("[anchorkit] ready") {
		let _ = app.emit(
			"progress",
			launch::Progress {
				stage: "ready".into(),
				done: 1,
				total: 1,
			},
		);
		if let Some(window) = app.get_webview_window("main") {
			let _ = window.minimize();
		}
	}
}

/// Brings the launcher's window back once the game has closed, if it stepped aside for it.
fn come_back(app: &tauri::AppHandle) {
	if let Some(window) = app.get_webview_window("main") {
		if window.is_minimized().unwrap_or(false) {
			let _ = window.unminimize();
			let _ = window.set_focus();
		}
	}
}

/// Opens a version's game folder in the file manager.
#[tauri::command]
fn open_instance(version: String, edition: Option<launch::Edition>) -> Result<(), String> {
	let dir = paths::instance(&launch::instance_of(&version, edition));
	std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
	std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" })
		.arg(dir)
		.spawn()
		.map_err(|e| e.to_string())?;
	Ok(())
}

/// Opens the crash report the last game left.
#[tauri::command]
fn open_crash_report(app: tauri::State<'_, AppState>) -> Result<(), String> {
	let path = app.last_crash.lock().unwrap().clone().ok_or("這次沒有留下當機報告。")?;
	report::open(&path).map_err(|e| e.to_string())
}

/// Packs a problem report for a version, shows it in the file manager and returns where it is.
#[tauri::command]
fn export_report(app: tauri::State<'_, AppState>, version: String, edition: Option<launch::Edition>) -> Result<String, String> {
	let instance = launch::instance_of(&version, edition);
	let game_dir = paths::instance(&instance);
	let notes = [
		format!("launcher: {}", env!("CARGO_PKG_VERSION")),
		format!("release: {:?} at {:?}", update::BUILD_TAG, update::BUILD_COMMIT),
		format!(
			"霧宿 mod: built in {MOD_VERSION}, gilded plays {}, woodland plays {}",
			modupdate::version(launch::Edition::Gilded),
			modupdate::version(launch::Edition::Woodland)
		),
		format!("game version: {version} (instance {instance})"),
		format!("system: {} {}", std::env::consts::OS, std::env::consts::ARCH),
		format!("hardware: {:?}", app.hardware),
		format!("advanced settings: {:?}", settings::load()),
		format!(
			"last game: {}",
			app.last_exit
				.lock()
				.unwrap()
				.clone()
				.unwrap_or_else(|| "not started in this session".into())
		),
		format!("mods: {}", report::mod_files(&game_dir).join(", ")),
	]
	.join("\n");
	// the tokens of Microsoft accounts must never leave the computer, even if a log printed one
	let secrets: Vec<String> = app
		.accounts
		.lock()
		.unwrap()
		.iter()
		.filter_map(|a| match a {
			Account::Microsoft {
				access_token,
				refresh_token,
				..
			} => Some([access_token.clone(), refresh_token.clone()]),
			Account::Offline { .. } => None,
		})
		.flatten()
		.collect();
	let output: Vec<String> = app.output.lock().unwrap().iter().cloned().collect();
	let path = report::export(&notes, &output, &game_dir, &secrets).map_err(|e| format!("{e:#}"))?;
	let _ = report::reveal(&path);
	Ok(path.display().to_string())
}

/// What the window shows about one version's folder: time played and the world backups.
#[derive(Serialize)]
struct InstanceInfo {
	played_seconds: u64,
	last_played: u64,
	backups: Vec<backup::Backup>,
}

/// Time played and world backups of a version.
#[tauri::command]
fn instance_info(version: String, edition: Option<launch::Edition>) -> InstanceInfo {
	let instance = launch::instance_of(&version, edition);
	let played = playtime::get(&instance);
	InstanceInfo {
		played_seconds: played.seconds,
		last_played: played.last_played,
		backups: backup::list(&instance),
	}
}

/// Puts a world backup back for a version; not while a game is starting or running.
#[tauri::command]
async fn restore_backup(
	app: tauri::AppHandle,
	version: String,
	edition: Option<launch::Edition>,
	name: String,
) -> Result<InstanceInfo, String> {
	let state = app.state::<AppState>();
	{
		let mut busy = state.launching.lock().unwrap();
		if *busy {
			return Err("遊戲正在執行，請先關閉遊戲再還原。".into());
		}
		*busy = true;
	}
	let instance = launch::instance_of(&version, edition);
	let game_dir = paths::instance(&instance);
	let result = tokio::task::spawn_blocking(move || backup::restore(&instance, &game_dir, &name))
		.await
		.map_err(|e| e.to_string())
		.and_then(|r| r.map_err(|e| format!("{e:#}")));
	*state.launching.lock().unwrap() = false;
	result.map(|()| instance_info(version, edition))
}

/// The latest releases of the mod an edition plays, for the news card; empty when GitHub cannot be reached.
#[tauri::command]
async fn mod_news(edition: Option<launch::Edition>) -> Vec<news::Item> {
	news::fetch(edition.unwrap_or_default()).await
}

/// Opens the page that turns a frostsilver world into a gilded one, in the browser.
#[tauri::command]
fn open_converter() -> Result<(), String> {
	std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" })
		.arg(CONVERTER)
		.spawn()
		.map_err(|e| e.to_string())?;
	Ok(())
}

/// Opens one of the mods' release pages in the browser.
#[tauri::command]
fn open_news(url: String) -> Result<(), String> {
	if !news::is_release_page(&url) {
		return Err("only the mods' release pages open from here".into());
	}
	std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" })
		.arg(url)
		.spawn()
		.map_err(|e| e.to_string())?;
	Ok(())
}

/// Whether this run is `--selftest-window`: the real window opens, and the run ends as soon as its page says how it went.
static SELFTEST_WINDOW: AtomicBool = AtomicBool::new(false);

/// How long `--selftest-window` waits for the page before calling the run a failure.
const SELFTEST_WINDOW_WAIT: std::time::Duration = std::time::Duration::from_secs(120);

/// A page's word on how it started, under `--selftest-window` (in a normal run it is ignored): ready once
/// everything it shows has been read in, or the error that stopped it. Once the launcher window is up, the
/// answer tells its page to open the update window the way the update mark does (`"update"`), and the run
/// ends when that window has reported in too.
#[tauri::command]
async fn selftest_report(app: tauri::AppHandle, window: tauri::WebviewWindow, ok: bool, detail: String) -> Option<&'static str> {
	if !SELFTEST_WINDOW.load(Ordering::Relaxed) {
		return None;
	}
	if !ok {
		eprintln!("selftest-window: the {} window failed: {detail}", window.label());
		std::process::exit(1);
	}
	println!("selftest-window: the {} window is up ({detail})", window.label());
	if window.label() == "update" {
		app.exit(0);
		return None;
	}
	Some("update")
}

/// `--selftest-update`: the update without the window, for automated checks. Asks for a newer
/// release, downloads and checks it, and swaps it in for this exe (without starting it), printing
/// each step and the new build's SHA-256.
fn selftest_update() -> anyhow::Result<()> {
	let runtime = tokio::runtime::Runtime::new()?;
	runtime.block_on(async {
		println!("this build: {:?} at {:?}", update::BUILD_TAG, update::BUILD_COMMIT);
		let Some(found) = update::check().await else {
			println!("no update offered");
			return Ok(());
		};
		println!("offered: {} at {}", found.tag, found.commit);
		let current = std::env::current_exe()?;
		let new = update::incoming(&current);
		update::download(&found.portable, &new, |done, total| {
			if done == total {
				println!("downloaded {done} bytes");
			}
		})
		.await?;
		update::swap(&current, &new)?;
		println!("swapped in; expected sha256 {}", found.portable.sha256);
		Ok(())
	})
}

/// `--selftest <version> <smooth|normal|ultra> <offline name> [mistinn jar|-] [skin png|-] [invite]`:
/// install and start without the window, printing progress, for automated checks. A skin given
/// here is used as both its wide and slim version; an invite joins that friend's room on start.
fn selftest(args: &[String]) -> anyhow::Result<()> {
	let version = args.get(2).cloned().unwrap_or_else(|| launch::MISTINN_VERSION.to_string());
	let preset: Preset = serde_json::from_value(serde_json::json!(args.get(3).cloned().unwrap_or_else(|| "normal".into())))?;
	let account = auth::offline(args.get(4).map_or("Hunter", String::as_str))?;
	// without an explicit jar (or with "-"), use the one built into this binary, as the window does
	let bundled: Vec<PathBuf> = match args.get(5).filter(|a| a.as_str() != "-") {
		Some(jar) => vec![PathBuf::from(jar)],
		None => vec![bundled::extract(&paths::root().join("bundled"))?],
	};
	if let (Some(png), Account::Offline { uuid, .. }) = (args.get(6).filter(|a| a.as_str() != "-"), &account) {
		let bytes = std::fs::read(png)?;
		skin::save(
			uuid,
			&skin::Skin {
				wide: bytes.clone(),
				slim: bytes,
				slim_arms: false,
			},
		)?;
	}
	// MISTINN_EDITION=woodland plays 霧宿：森語 instead, and frostsilver the edition the window no longer offers: the jar
	// given, or without one its newest release
	let edition = match std::env::var("MISTINN_EDITION").as_deref() {
		Ok("frostsilver") => launch::Edition::Frostsilver,
		Ok("woodland") => launch::Edition::Woodland,
		_ => launch::Edition::Gilded,
	};
	let given = args.get(5).is_some_and(|a| a != "-");
	let hw = hardware::detect();
	println!("hardware: {hw:?}");
	println!("settings: {:?}", presets::settings(preset, &hw));
	let runtime = tokio::runtime::Runtime::new()?;
	let outcome = runtime.block_on(launch::run(
		launch::Request {
			version,
			edition,
			preset,
			bundled,
			mod_updates: edition == launch::Edition::Woodland && !given,
			invite: args.get(7).and_then(|code| invite::parse(code)),
			world: None,
			// the launcher's own choices only, whatever this computer's player has set
			advanced: Advanced {
				backups: false,
				..Advanced::default()
			},
		},
		async { Ok(account) },
		&hw,
		|p| {
			if p.done == p.total || p.done % 500 == 0 {
				println!("[{}] {}/{}", p.stage, p.done, p.total);
			}
		},
		|line| println!("{line}"),
	))?;
	println!("game ended: {outcome:?}");
	Ok(())
}

/// Asks once, at start, whether a newer launcher is out, and keeps the answer for the update window.
#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> Option<update::Available> {
	let found = update::check().await;
	app.state::<AppState>().update.lock().unwrap().clone_from(&found);
	found
}

/// The newer launcher found at start, for the update window.
#[tauri::command]
fn update_info(app: tauri::State<'_, AppState>) -> Option<update::Available> {
	app.update.lock().unwrap().clone()
}

/// Opens the update window, or brings it forward when it is already open. Async on purpose: on Windows a
/// window built from a synchronous command waits on the `WebView2` thread that is itself waiting on the
/// command, and the new window stays white for good.
#[tauri::command]
async fn update_open(app: tauri::AppHandle) -> Result<(), String> {
	if let Some(window) = app.get_webview_window("update") {
		let _ = window.set_focus();
		return Ok(());
	}
	tauri::WebviewWindowBuilder::new(&app, "update", tauri::WebviewUrl::App("update.html".into()))
		.title("更新霧宿啟動器")
		.inner_size(460.0, 380.0)
		.resizable(false)
		.center()
		.build()
		.map_err(|e| e.to_string())?;
	Ok(())
}

/// How far an update has got, sent to the update window.
#[derive(Clone, Serialize)]
struct UpdateProgress {
	/// `download`, `install`, `installer` or `restart`.
	stage: &'static str,
	done: u64,
	total: u64,
}

/// Downloads and installs the newer launcher found at start, then starts it. Not while a game is
/// being started: the two would fight over the launcher.
#[tauri::command]
async fn update_apply(app: tauri::AppHandle) -> Result<(), String> {
	let state = app.state::<AppState>();
	let available = state.update.lock().unwrap().clone().ok_or("no update is available")?;
	{
		let mut busy = state.launching.lock().unwrap();
		if *busy {
			return Err("the game is starting: update after it has closed".into());
		}
		*busy = true;
	}
	let result = install_update(&app, &available).await;
	if result.is_err() {
		*state.launching.lock().unwrap() = false;
	}
	result.map_err(|e| format!("{e:#}"))
}

/// Puts the new build in place of the running one and starts it. Where the launcher's folder cannot
/// be written (an install for every user), the release's installer is started instead.
async fn install_update(app: &tauri::AppHandle, available: &update::Available) -> anyhow::Result<()> {
	let send = |stage: &'static str, done: u64, total: u64| {
		let _ = app.emit_to("update", "update-progress", UpdateProgress { stage, done, total });
	};
	let current = std::env::current_exe()?;
	let new = update::incoming(&current);
	let writable = std::fs::File::create(&new).is_ok();
	let _ = std::fs::remove_file(&new);
	let next = if writable {
		update::download(&available.portable, &new, |done, total| send("download", done, total)).await?;
		send("install", 0, 0);
		update::swap(&current, &new)?;
		send("restart", 0, 0);
		current
	} else {
		let installer = available
			.installer
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("the launcher's folder cannot be written, and the release has no installer"))?;
		let path = std::env::temp_dir().join(&installer.name);
		update::download(installer, &path, |done, total| send("download", done, total)).await?;
		send("installer", 0, 0);
		path
	};
	std::process::Command::new(&next).spawn()?;
	// let the window show the last step before this launcher closes
	tokio::time::sleep(std::time::Duration::from_millis(900)).await;
	app.exit(0);
	Ok(())
}

/// Starts the window, or with `--selftest` installs and starts one game without it. `--selftest-window` opens the
/// window as usual and ends the run once its page has started (exit 0) or failed (exit 1), or after two minutes of
/// silence (exit 1): CI's check that the launcher actually opens.
fn main() {
	let args: Vec<String> = std::env::args().collect();
	if args.get(1).map(String::as_str) == Some("--selftest-window") {
		SELFTEST_WINDOW.store(true, Ordering::Relaxed);
		std::thread::spawn(|| {
			std::thread::sleep(SELFTEST_WINDOW_WAIT);
			eprintln!(
				"selftest-window: the page never reported in after {} s",
				SELFTEST_WINDOW_WAIT.as_secs()
			);
			std::process::exit(1);
		});
	}
	if args.get(1).map(String::as_str) == Some("--selftest") {
		if let Err(e) = selftest(&args) {
			eprintln!("selftest failed: {e:#}");
			std::process::exit(1);
		}
		return;
	}
	if args.get(1).map(String::as_str) == Some("--selftest-update") {
		if let Err(e) = selftest_update() {
			eprintln!("update selftest failed: {e:#}");
			std::process::exit(1);
		}
		return;
	}
	// what the last update left behind: the build it replaced, or a download that never finished
	if let Ok(exe) = std::env::current_exe() {
		update::clean_up(&exe);
	}
	// a newer mod release is fetched while the window opens, so pressing play does not wait for it
	if !SELFTEST_WINDOW.load(Ordering::Relaxed) {
		tauri::async_runtime::spawn(async {
			modupdate::refresh(launch::Edition::Gilded, |_| {}).await;
			// 森語 is fetched once somebody has played it, not for everyone who opens the launcher
			let edition = launch::Edition::Woodland;
			if modupdate::cached(edition).is_some() {
				modupdate::refresh(edition, |_| {}).await;
			}
		});
	}
	tauri::Builder::default()
		.manage(AppState {
			hardware: hardware::detect(),
			accounts: Mutex::new(auth::load()),
			launching: Mutex::new(false),
			update: Mutex::new(None),
			output: Mutex::new(VecDeque::new()),
			last_exit: Mutex::new(None),
			last_crash: Mutex::new(None),
		})
		// the screenshot wall's pictures, straight from the instances' screenshots folders
		.register_uri_scheme_protocol("shot", |_, request| shots::serve(request.uri().path()))
		.invoke_handler(tauri::generate_handler![
			state,
			versions,
			add_offline,
			remove_account,
			set_skin,
			clear_skin,
			carry_on,
			wardrobe,
			wear_skin,
			wear_cape,
			list_accounts,
			microsoft_start,
			microsoft_open,
			microsoft_finish,
			play,
			check_invite,
			open_instance,
			update_check,
			update_info,
			update_open,
			update_apply,
			selftest_report,
			save_advanced,
			open_crash_report,
			export_report,
			instance_info,
			restore_backup,
			mod_news,
			open_news,
			open_converter,
			library::worlds,
			library::backup_world,
			library::restore_world,
			library::open_world,
			library::screenshots,
			library::copy_shot,
			library::reveal_shot,
			library::open_shots,
			library::open_mods
		])
		.run(tauri::generate_context!())
		.expect("error while running the launcher");
}

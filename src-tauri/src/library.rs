//! The window's commands for what an instance holds: its worlds (with their own backups), its screenshots and its
//! mods folder. Every command takes the version and the edition the window shows, so the frostsilver edition always
//! reaches its own folder.

use crate::launch::{self, Edition};
use crate::{backup, paths, shots, worlds, AppState};
use tauri::Manager;

/// Opens a folder in the file manager, making it first when it is not there yet.
fn reveal(dir: &std::path::Path) -> Result<(), String> {
	std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
	std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" })
		.arg(dir)
		.spawn()
		.map_err(|e| e.to_string())?;
	Ok(())
}

/// The worlds of a version, the most recently played first. Measuring them reads every file's size, so it is done
/// away from the window's own thread.
#[tauri::command]
pub async fn worlds(version: String, edition: Option<Edition>) -> Vec<worlds::World> {
	let instance = launch::instance_of(&version, edition);
	tokio::task::spawn_blocking(move || worlds::list(&instance, &paths::instance(&instance)))
		.await
		.unwrap_or_default()
}

/// Runs `work` on a world while no game starts or runs, and answers with the worlds as they are afterwards.
async fn with_world(
	app: tauri::AppHandle,
	version: String,
	edition: Option<Edition>,
	folder: String,
	work: impl FnOnce(&str, &std::path::Path, &str) -> anyhow::Result<()> + Send + 'static,
) -> Result<Vec<worlds::World>, String> {
	let instance = launch::instance_of(&version, edition);
	let game_dir = paths::instance(&instance);
	// a world gone from the folder can still come back from its own backups
	if !worlds::safe_folder(&folder) || (!worlds::exists(&game_dir, &folder) && backup::list_world(&instance, &folder).is_empty()) {
		return Err("找不到這個世界。".into());
	}
	let state = app.state::<AppState>();
	{
		let mut busy = state.launching.lock().unwrap();
		if *busy {
			return Err("遊戲正在執行，請先關閉遊戲。".into());
		}
		*busy = true;
	}
	let (inner, dir) = (instance.clone(), game_dir.clone());
	let result = tokio::task::spawn_blocking(move || work(&inner, &dir, &folder))
		.await
		.map_err(|e| e.to_string())
		.and_then(|r| r.map_err(|e| format!("{e:#}")));
	*state.launching.lock().unwrap() = false;
	result.map(|()| worlds::list(&instance, &game_dir))
}

/// Backs one world up now.
#[tauri::command]
pub async fn backup_world(
	app: tauri::AppHandle,
	version: String,
	edition: Option<Edition>,
	folder: String,
) -> Result<Vec<worlds::World>, String> {
	with_world(app, version, edition, folder, |instance, game_dir, folder| {
		backup::create_world(instance, game_dir, folder).map(|_| ())
	})
	.await
}

/// Puts one backup of one world back; the world there now is backed up first, and the other worlds stay as they are.
#[tauri::command]
pub async fn restore_world(
	app: tauri::AppHandle,
	version: String,
	edition: Option<Edition>,
	folder: String,
	name: String,
) -> Result<Vec<worlds::World>, String> {
	with_world(app, version, edition, folder, move |instance, game_dir, folder| {
		backup::restore_world(instance, game_dir, folder, &name)
	})
	.await
}

/// Opens a world's folder in the file manager.
#[tauri::command]
pub fn open_world(version: String, edition: Option<Edition>, folder: String) -> Result<(), String> {
	let game_dir = paths::instance(&launch::instance_of(&version, edition));
	if !worlds::exists(&game_dir, &folder) {
		return Err("找不到這個世界。".into());
	}
	reveal(&game_dir.join("saves").join(folder))
}

/// The newest screenshots of a version.
#[tauri::command]
pub fn screenshots(version: String, edition: Option<Edition>) -> Vec<shots::Shot> {
	shots::list(&launch::instance_of(&version, edition))
}

/// Puts a screenshot on the clipboard.
#[tauri::command]
pub async fn copy_shot(version: String, edition: Option<Edition>, name: String) -> Result<(), String> {
	let file = shots::file(&launch::instance_of(&version, edition), &name).ok_or("找不到這張截圖。")?;
	tokio::task::spawn_blocking(move || shots::copy(&file))
		.await
		.map_err(|e| e.to_string())?
		.map_err(|e| format!("{e:#}"))
}

/// Shows a screenshot in the file manager, picked out in its folder.
#[tauri::command]
pub fn reveal_shot(version: String, edition: Option<Edition>, name: String) -> Result<(), String> {
	let file = shots::file(&launch::instance_of(&version, edition), &name).ok_or("找不到這張截圖。")?;
	crate::report::reveal(&file).map_err(|e| e.to_string())
}

/// Opens the screenshots folder of a version.
#[tauri::command]
pub fn open_shots(version: String, edition: Option<Edition>) -> Result<(), String> {
	reveal(&paths::instance(&launch::instance_of(&version, edition)).join("screenshots"))
}

/// Opens the mods folder of a version: the player's own mods go there beside the ones the launcher puts in.
#[tauri::command]
pub fn open_mods(version: String, edition: Option<Edition>) -> Result<(), String> {
	reveal(&paths::instance(&launch::instance_of(&version, edition)).join("mods"))
}

#[cfg(test)]
mod tests {
	#[test]
	fn each_edition_reaches_its_own_folder() {
		use crate::launch::{instance_of, Edition};
		assert_eq!(instance_of("1.21.11", Some(Edition::Frostsilver)), "mistinn-frostsilver");
		assert_eq!(instance_of("1.21.11", Some(Edition::Woodland)), "mistinn-woodland");
		assert_eq!(instance_of("26.3", Some(Edition::Gilded)), "mistinn");
		assert_eq!(instance_of("1.21.11", None), "play-1.21.11");
	}
}

//! Prepares everything a version needs and starts the game.

use crate::auth::Account;
use crate::hardware::Hardware;
use crate::net::{self, Download};
use crate::presets::{self, Preset};
use crate::settings::{self, Advanced};
use crate::{backup, bundled, fabric, java, modupdate, mojang, neoforge, pack, paths, playtime, report};
use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};

/// The game version 霧宿：追放 is made for.
pub const MISTINN_VERSION: &str = "26.3";

/// The garbage collector the game runs with unless the player picks another: G1 tuned as the official launcher ships
/// it. A younger generation and a 50 ms pause target give more frequent but shorter collections, which the player
/// feels less than the rare long ones a 200 ms target allows.
const G1_ARGS: [&str; 7] = [
	"-XX:+UnlockExperimentalVMOptions",
	"-XX:+UseG1GC",
	"-XX:G1NewSizePercent=20",
	"-XX:G1ReservePercent=20",
	"-XX:MaxGCPauseMillis=50",
	"-XX:G1HeapRegionSize=32M",
	"-XX:+ParallelRefProcEnabled",
];

/// Smaller headers on every object in memory, as the official launcher has them on for the same versions: the game
/// keeps about a twelfth less in memory, and runs no slower for it.
const COMPACT_HEADERS: &str = "-XX:+UseCompactObjectHeaders";
/// The first Java that takes [`COMPACT_HEADERS`] without being told to unlock it; an older one does not start with it.
const COMPACT_HEADERS_SINCE: u64 = 25;

/// How far a launch has got, sent to the window as it goes.
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
	pub stage: String,
	pub done: usize,
	pub total: usize,
}

/// What to start: a game version, a way to play and the mod jars that come with the launcher.
pub struct Request {
	pub version: String,
	/// What to play: the gilded (Fabric) or the frostsilver (`NeoForge`) edition of 霧宿：追放, or 霧宿：森語.
	pub edition: Edition,
	pub preset: Preset,
	/// The 霧宿 mod jars shipped with the launcher.
	pub bundled: Vec<PathBuf>,
	/// Whether a newer 霧宿 release may replace those jars: on for the window, off for a self-test,
	/// which plays exactly the jar it was given.
	pub mod_updates: bool,
	/// A friend's room to join on start (霧宿 only).
	pub invite: Option<crate::invite::Invite>,
	/// A world of this instance to open on start, by its folder under `saves`; an invite goes first.
	pub world: Option<String>,
	/// The player's advanced settings.
	pub advanced: Advanced,
}

/// How a game ended.
#[derive(Debug, Clone)]
pub struct Outcome {
	/// Whether the game closed normally.
	pub success: bool,
	/// The process's exit code, when it had one.
	pub code: Option<i32>,
	/// The crash report the game wrote, when it wrote one.
	pub crash_report: Option<PathBuf>,
	/// How long the game ran, in seconds.
	pub seconds: u64,
}

/// What there is to play: the two editions of 霧宿：追放 (鎏金, gilded, on Fabric, and 霜銀, frostsilver, on
/// `NeoForge`), and 霧宿：森語, woodland, a work of its own on Fabric. 霜銀 is no longer supported (2026-12-22) and the
/// window no longer offers it: it stays here for the worlds and backups players have of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
	#[default]
	Gilded,
	Frostsilver,
	Woodland,
}

/// The folder a version of an edition plays in: the frostsilver edition and 森語 always play the 霧宿 version, whatever
/// version the picker shows, and each keeps its worlds apart from the gilded edition's.
pub fn instance_of(version: &str, edition: Option<Edition>) -> String {
	match edition.unwrap_or_default() {
		Edition::Gilded => instance_id(version),
		Edition::Frostsilver => "mistinn-frostsilver".to_string(),
		Edition::Woodland => "mistinn-woodland".to_string(),
	}
}

/// The folder a version plays in: the 霧宿 version has its own, every other version one apiece.
pub fn instance_id(version: &str) -> String {
	if version == MISTINN_VERSION {
		"mistinn".to_string()
	} else {
		format!("play-{version}")
	}
}

/// Everything from download to the running game, which it waits for. `report` receives progress;
/// `log` game output.
pub async fn run(
	request: Request,
	account: impl Future<Output = Result<Account>>,
	hw: &Hardware,
	report: impl Fn(Progress) + Send + Sync + Clone + 'static,
	log: impl Fn(String) + Send + Sync + Clone + 'static,
) -> Result<Outcome> {
	let id = &request.version;
	let mistinn = id == MISTINN_VERSION;
	let frost = request.edition == Edition::Frostsilver;
	let woodland = request.edition == Edition::Woodland;
	if (frost || woodland) && !mistinn {
		anyhow::bail!("{:?} plays on {MISTINN_VERSION} only", request.edition);
	}
	// what only 霧宿：追放 understands: invites, and a skin handed to the mod
	let exile = mistinn && !woodland;
	let instance = instance_of(id, Some(request.edition));
	let stage = |name: &str| {
		let report = report.clone();
		let name = name.to_string();
		move |done: usize, total: usize| {
			report(Progress {
				stage: name.clone(),
				done,
				total,
			});
		}
	};

	stage("version")(0, 1);
	let version = mojang::version_json(id).await?;

	let mut settings = presets::settings(request.preset, hw);
	if woodland {
		// the mist that closes the valley is drawn by the mod, and Complementary draws its own over it
		settings.shaders = false;
	}
	// what has to be asked for over the network before a start, none of it waiting for the rest: Java, the loader, the
	// builds of the launcher's own set of mods, and the account's sign-in
	let java = async {
		if request.advanced.java_path.is_empty() {
			let component = java::component_of(&version);
			java::ensure(&component, stage("java")).await
		} else {
			let own = settings::java_path(&request.advanced.java_path).map_err(anyhow::Error::msg)?;
			log(format!("[launcher] using the player's own Java: {}", own.display()));
			Ok(own)
		}
	};
	let fabric = async {
		if frost {
			return Ok(None);
		}
		fabric::find(id).await
	};
	let builds = async {
		if frost || (!mistinn && !request.advanced.auto_mods) {
			return Ok(pack::Builds::default());
		}
		Ok(pack::look_up(id, mistinn, &settings).await)
	};
	let (java, fabric, builds, account) = tokio::try_join!(java, fabric, builds, account)?;
	if mistinn && !frost && fabric.is_none() {
		anyhow::bail!("Fabric 說它還不支援 {id}，遊戲先不打開，免得世界少了模組。");
	}

	// the loader on top of vanilla: NeoForge for the frostsilver edition (installed once with its
	// own installer), Fabric for everything else that Fabric supports
	let loader_profile = if frost {
		stage("loader")(0, 1);
		neoforge::ensure(&java, log.clone()).await?;
		stage("loader")(1, 1);
		Some(neoforge::profile()?)
	} else {
		fabric
	};

	let libs = mojang::libraries(&version);
	let client = mojang::client_jar(&version, id)?;
	let logging = mojang::logging(&version);
	let mut downloads: Vec<Download> = libs.downloads.clone();
	downloads.push(client.clone());
	if let Some((file, _)) = &logging {
		downloads.push(file.clone());
	}
	if let Some(profile) = &loader_profile {
		downloads.extend(profile.libraries.iter().cloned());
	}
	net::fetch_all(downloads, stage("libraries")).await?;

	let (asset_index, asset_downloads) = mojang::assets(&version).await?;
	net::fetch_all(asset_downloads, stage("assets")).await?;

	let game_dir = paths::instance(&instance);
	std::fs::create_dir_all(&game_dir)?;
	if frost {
		// the frostsilver mod: its newest release this launcher can play, else the release of the
		// version built in
		stage("mods")(0, 1);
		let cache = game_dir.join(".mistinn-mods");
		std::fs::create_dir_all(&cache)?;
		let fetched = if request.mod_updates {
			modupdate::refresh(Edition::Frostsilver, log.clone()).await
		} else {
			None
		};
		let jar = match fetched {
			Some(fetched) => fetched.path,
			None => neoforge::mod_jar(modupdate::BUILT_IN, &cache).await?,
		};
		neoforge::install_mod(&jar, &game_dir)?;
		// Rust Anchor Kit goes beside it, straight into the mods folder
		bundled::extract_kit(&game_dir.join("mods"))?;
		// and the relay, so a frostsilver room can be reached from anywhere, as a gilded one can; without it
		// the game still plays, and a room opens by direct address only
		match pack::install_relay(id, "neoforge", &game_dir).await {
			Ok(Some(file)) => log(format!("[launcher] relay for rooms: {file}")),
			Ok(None) => log("[launcher] no relay build to fetch: rooms open by direct address only".to_string()),
			Err(e) => log(format!("[launcher] relay not installed, rooms open by direct address only: {e:#}")),
		}
		neoforge::no_early_window(&game_dir)?;
		neoforge::no_load_warnings(&game_dir)?;
		stage("mods")(1, 1);
	} else if loader_profile.is_some() {
		stage("mods")(0, 1);
		// the gilded mod: a newer release's jar when one is out and plays here, else the built-in one
		let mut bundled: Vec<PathBuf> = if !mistinn {
			vec![]
		} else if woodland {
			vec![woodland_jar(&request, log.clone()).await?]
		} else if !request.mod_updates {
			request.bundled.clone()
		} else if let Some(fetched) = modupdate::refresh(Edition::Gilded, log.clone()).await {
			vec![fetched.path]
		} else {
			request.bundled.clone()
		};
		// Rust Anchor Kit rides with the 霧宿 mod, installed and cleared out with the bundled jars
		if mistinn {
			bundled.push(bundled::extract_kit(&paths::root().join("bundled"))?);
		}
		let cache = game_dir.join(".mistinn-mods");
		std::fs::create_dir_all(&cache)?;
		if !mistinn && !request.advanced.auto_mods {
			// the player's own mods only: the loader, and nothing of the launcher's beside them
			pack::clear(&game_dir, &cache)?;
			log("[launcher] own mods only: none of the launcher's set installed".to_string());
			stage("mods")(1, 1);
		} else {
			let plan = pack::resolve(mistinn, &settings, &builds, &cache, &bundled).await?;
			if mistinn && plan.missing.iter().any(|m| m == pack::API_MOD) {
				// going on would clear away the mods already there and start a game that cannot load
				anyhow::bail!("模組網站（Modrinth）沒有回應，遊戲還少幾個必要的模組。請檢查網路，過一會兒再試一次。");
			}
			pack::install(&plan, &game_dir, &cache, &bundled, stage("mods")).await?;
			if !plan.missing.is_empty() {
				log(format!(
					"[launcher] no build for this version, skipped: {}",
					plan.missing.join(", ")
				));
			}
			for note in &plan.notes {
				log(format!("[launcher] {note}"));
			}
		}
	}
	if request.advanced.backups {
		stage("backup")(0, 1);
		let instance = instance.clone();
		let dir = game_dir.clone();
		match tokio::task::spawn_blocking(move || backup::create(&instance, &dir)).await? {
			Ok(Some(made)) => log(format!("[launcher] worlds backed up: {} ({} bytes)", made.name, made.size)),
			Ok(None) => {}
			// a failed backup is no reason to keep the player from playing
			Err(e) => log(format!("[launcher] could not back up the worlds: {e:#}")),
		}
	}
	let options = game_dir.join("options.txt");
	let first_time = !options.exists();
	presets::write_options(&options, &settings, first_time)?;
	if request.advanced.quiet_prompts {
		presets::quiet_options(&options)?;
	}
	if mistinn {
		// Rust Anchor Kit's switches the launcher holds: its own settings file keeps the rest as the player left them
		let advanced = &request.advanced;
		bundled::kit_switches(
			&game_dir,
			&[
				("quiet_background", advanced.quiet_background),
				("quiet_prompts", advanced.quiet_prompts),
				// a world opens without asking for a backup only while the launcher makes one before every start
				("skip_experimental_warning", advanced.quiet_prompts && advanced.backups),
			],
		)?;
	}
	// an offline account's own skin: handed to the 霧宿 mod, which shows it to everyone in the
	// world; on other versions a resource pack in place of the default skins
	let mut skin_args: Vec<String> = vec![];
	if exile {
		let mut skin = crate::skin::for_mod(&game_dir, &account)?;
		if let Account::Microsoft { uuid, .. } = &account {
			// a room asks nobody for an account, so the mod is handed what this one wears, to show the others
			let (worn, cape) = crate::wardrobe::for_mod(uuid);
			skin = worn;
			if let Some(cape) = cape {
				skin_args.push(format!("-Dmistinn.cape={}", cape.display()));
			}
			if let Some(earlier) = account.earlier() {
				// who the worlds knew this player as before they signed in: their things are kept under it
				skin_args.push(format!("-Dmistinn.identity.name={}", earlier.name));
				skin_args.push(format!("-Dmistinn.identity.uuid={}", earlier.uuid));
				log("[launcher] carrying on from the earlier offline account".to_string());
			}
		}
		if let Some((file, slim)) = skin {
			skin_args.push(format!("-Dmistinn.skin={}", file.display()));
			skin_args.push(format!("-Dmistinn.skin.slim={slim}"));
			log("[launcher] skin handed to the mod".to_string());
		}
	} else if crate::skin::apply(&game_dir, &account)? {
		log("[launcher] offline skin pack on".to_string());
	}

	let natives = paths::versions().join(id).join("natives");
	unpack_natives(&libs.natives, &natives)?;

	// classpath: the loader's libraries win over vanilla ones of the same artifact
	let mut classpath: Vec<PathBuf> = vec![];
	let mut placed: HashSet<String> = HashSet::new();
	if let Some(profile) = &loader_profile {
		for lib in &profile.libraries {
			placed.insert(artifact_key(&lib.path));
			classpath.push(lib.path.clone());
		}
	}
	for path in &libs.classpath {
		if placed.insert(artifact_key(path)) {
			classpath.push(path.clone());
		}
	}
	classpath.push(client.path.clone());
	let separator = if cfg!(windows) { ";" } else { ":" };
	let classpath_text = classpath
		.iter()
		.map(|p| p.to_string_lossy().to_string())
		.collect::<Vec<_>>()
		.join(separator);

	let (name, uuid, token, user_type) = match &account {
		Account::Microsoft {
			name, uuid, access_token, ..
		} => (name.clone(), uuid.clone(), access_token.clone(), "msa"),
		Account::Offline { name, uuid } => (name.clone(), uuid.clone(), "0".to_string(), "legacy"),
	};
	let vars = [
		("auth_player_name", name),
		("version_name", id.clone()),
		("game_directory", game_dir.to_string_lossy().to_string()),
		("assets_root", paths::assets().to_string_lossy().to_string()),
		("game_assets", paths::assets().to_string_lossy().to_string()),
		("assets_index_name", asset_index),
		("auth_uuid", uuid),
		("auth_access_token", token.clone()),
		("auth_session", token),
		("clientid", String::new()),
		("auth_xuid", String::new()),
		("user_type", user_type.to_string()),
		("version_type", "Mistinn Launcher".to_string()),
		("user_properties", "{}".to_string()),
		("natives_directory", natives.to_string_lossy().to_string()),
		("launcher_name", "mistinn-launcher".to_string()),
		("launcher_version", env!("CARGO_PKG_VERSION").to_string()),
		("classpath", classpath_text),
		("classpath_separator", separator.to_string()),
		("library_directory", paths::libraries().to_string_lossy().to_string()),
	];
	let substitute = |arg: &str| -> String {
		let mut out = arg.to_string();
		for (k, v) in &vars {
			out = out.replace(&format!("${{{k}}}"), v);
		}
		out
	};

	let memory_mb = request.advanced.memory_mb.unwrap_or(settings.memory_mb);
	let own = settings::split_args(&request.advanced.jvm_args).map_err(anyhow::Error::msg)?;
	let mut jvm: Vec<String> = vec![
		format!("-Xmx{memory_mb}M"),
		format!("-Xms{}M", (memory_mb / 2).max(1024).min(memory_mb)),
	];
	// a collector the player picks replaces the launcher's: the JVM will not start with two
	if !own.iter().any(|arg| chooses_collector(arg)) {
		jvm.extend(G1_ARGS.iter().map(ToString::to_string));
	}
	// what the player's own Java can take is not known here
	if request.advanced.java_path.is_empty() && takes_compact_headers(&version) {
		jvm.push(COMPACT_HEADERS.into());
	}
	jvm.push("-Dfile.encoding=UTF-8".into());
	if let Some((_, argument)) = &logging {
		jvm.push(argument.clone());
	}
	jvm.extend(skin_args);
	let invite = request.invite.as_ref().filter(|_| exile);
	if let Some(invite) = invite {
		jvm.push(format!("-Dmistinn.invite={}", invite.code));
	}
	let mut game: Vec<String> = vec![];
	if version.pointer("/arguments").is_some() {
		jvm.extend(arguments(&version, "jvm").iter().map(|a| substitute(a)));
		game.extend(arguments(&version, "game").iter().map(|a| substitute(a)));
	} else {
		// before 1.13: one argument string, and the classpath set by hand
		jvm.push(format!("-Djava.library.path={}", natives.display()));
		jvm.push("-cp".into());
		jvm.push(substitute("${classpath}"));
		if let Some(legacy) = version.get("minecraftArguments").and_then(|a| a.as_str()) {
			game.extend(legacy.split_whitespace().map(&substitute));
		}
	}
	let mut main_class = version.get("mainClass").and_then(|m| m.as_str()).unwrap_or_default().to_string();
	if let Some(profile) = &loader_profile {
		jvm.extend(profile.jvm_args.iter().map(|a| substitute(a)));
		game.extend(profile.game_args.iter().map(|a| substitute(a)));
		main_class = profile.main_class.clone();
	}
	// the player's own arguments come last, so they win over the launcher's
	jvm.extend(own);
	if let Some(invite) = invite {
		// straight into the friend's room once the game has loaded
		game.push("--quickPlayMultiplayer".into());
		game.push(invite.address());
		log(format!("[launcher] joining {}", invite.address()));
	} else if let Some(world) = request.world.as_deref() {
		if !crate::worlds::exists(&game_dir, world) {
			log(format!("[launcher] no world {world} here: starting at the title"));
		} else if let Some(told) = crate::worlds::told(world, mistinn) {
			// straight into the world once the game has loaded (after the 霧宿 opening, which comes first)
			game.push("--quickPlaySingleplayer".into());
			game.push(told);
			log(format!("[launcher] opening the world {world}"));
		} else {
			log(format!(
				"[launcher] the world {world} cannot be named to this version of the game: starting at the title"
			));
		}
	}

	stage("start")(1, 1);
	let started = std::time::SystemTime::now();
	playtime::started(&instance, started.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
	let mut command = tokio::process::Command::new(&java);
	command
		.args(&jvm)
		.arg(&main_class)
		.args(&game)
		.current_dir(&game_dir)
		.stdout(Stdio::piped())
		.stderr(Stdio::piped());
	let mut child = command.spawn().with_context(|| format!("starting {}", java.display()))?;
	for stream in [
		child
			.stdout
			.take()
			.map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
		child
			.stderr
			.take()
			.map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
	]
	.into_iter()
	.flatten()
	{
		let log = log.clone();
		tokio::spawn(async move {
			let mut lines = BufReader::new(stream).lines();
			while let Ok(Some(line)) = lines.next_line().await {
				log(line);
			}
		});
	}
	let status = child.wait().await?;
	let seconds = started.elapsed().map_or(0, |d| d.as_secs());
	playtime::add(&instance, seconds);
	log(format!("[launcher] the game exited ({status})"));
	Ok(Outcome {
		success: status.success(),
		code: status.code(),
		crash_report: report::crash_since(&game_dir, started),
		seconds,
	})
}

/// The 森語 mod to play. None is built into the launcher: it comes from its own releases, and the one fetched last plays
/// when GitHub cannot be reached. A self-test plays the jar it was given.
async fn woodland_jar(request: &Request, log: impl Fn(String)) -> Result<PathBuf> {
	if !request.mod_updates {
		return request.bundled.first().cloned().context("no 森語 jar was given");
	}
	modupdate::refresh(Edition::Woodland, log)
		.await
		.map(|fetched| fetched.path)
		.context("拿不到《霧宿：森語》的模組。第一次出發需要連上 GitHub，請檢查網路後再試一次。")
}

/// The modern argument list of one kind ("jvm" or "game"), with rule-gated entries resolved.
fn arguments(version: &Value, kind: &str) -> Vec<String> {
	let mut out = vec![];
	for arg in version
		.pointer(&format!("/arguments/{kind}"))
		.and_then(|a| a.as_array())
		.into_iter()
		.flatten()
	{
		match arg {
			Value::String(s) => out.push(s.clone()),
			Value::Object(o) if mojang::rules_allow(o.get("rules")) => match o.get("value") {
				Some(Value::String(s)) => out.push(s.clone()),
				Some(Value::Array(a)) => out.extend(a.iter().filter_map(|v| v.as_str().map(String::from))),
				_ => {}
			},
			_ => {}
		}
	}
	out
}

/// "group/name" of a library jar under the libraries folder, to spot two versions of one library.
fn artifact_key(path: &Path) -> String {
	let relative = path.strip_prefix(paths::libraries()).unwrap_or(path);
	let parts: Vec<String> = relative.iter().map(|p| p.to_string_lossy().to_string()).collect();
	if parts.len() >= 4 {
		let file = &parts[parts.len() - 1];
		let name = &parts[parts.len() - 3];
		let version = &parts[parts.len() - 2];
		// keep classifiers apart: natives jars are separate artifacts
		let classifier = file
			.strip_prefix(&format!("{name}-{version}"))
			.and_then(|rest| rest.strip_suffix(".jar"))
			.unwrap_or("");
		format!("{}/{name}{classifier}", parts[..parts.len() - 3].join("/"))
	} else {
		relative.to_string_lossy().to_string()
	}
}

/// Unpacks old-style native library jars into the natives folder.
fn unpack_natives(jars: &[PathBuf], into: &Path) -> Result<()> {
	if jars.is_empty() {
		return Ok(());
	}
	std::fs::create_dir_all(into)?;
	for jar in jars {
		let file = std::fs::File::open(jar)?;
		let mut archive = zip::ZipArchive::new(file)?;
		for i in 0..archive.len() {
			let mut entry = archive.by_index(i)?;
			let name = entry.name()?.to_string();
			if entry.is_dir() || name.starts_with("META-INF") {
				continue;
			}
			// only plain file names: never let an archive write outside the folder
			let Some(file_name) = Path::new(&name).file_name() else { continue };
			let mut out = std::fs::File::create(into.join(file_name))?;
			std::io::copy(&mut entry, &mut out)?;
		}
	}
	Ok(())
}

/// Whether a JVM argument picks a garbage collector (`-XX:+UseZGC`, `-XX:+UseShenandoahGC` and the like).
fn chooses_collector(arg: &str) -> bool {
	arg.starts_with("-XX:+Use") && arg.ends_with("GC")
}

/// Whether the Java a version is played with takes [`COMPACT_HEADERS`].
fn takes_compact_headers(version: &Value) -> bool {
	version
		.pointer("/javaVersion/majorVersion")
		.and_then(Value::as_u64)
		.is_some_and(|java| java >= COMPACT_HEADERS_SINCE)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_a_java_that_takes_compact_headers_is_given_them() {
		let java = |major: u64| serde_json::json!({"javaVersion": {"majorVersion": major}});
		assert!(takes_compact_headers(&java(25)));
		for older in [8, 17, 21, 24] {
			assert!(!takes_compact_headers(&java(older)), "{older}");
		}
		assert!(!takes_compact_headers(&serde_json::json!({})), "the oldest versions do not say");
	}

	#[test]
	fn artifact_keys_ignore_versions_but_not_classifiers() {
		let lib = paths::libraries();
		let a = artifact_key(&lib.join("org/ow2/asm/asm/9.8/asm-9.8.jar"));
		let b = artifact_key(&lib.join("org/ow2/asm/asm/9.9/asm-9.9.jar"));
		let n = artifact_key(&lib.join("org/lwjgl/lwjgl/3.4.3/lwjgl-3.4.3-natives-windows.jar"));
		let j = artifact_key(&lib.join("org/lwjgl/lwjgl/3.4.3/lwjgl-3.4.3.jar"));
		assert_eq!(a, b);
		assert_ne!(n, j);
	}

	#[test]
	fn a_collector_the_player_picks_is_told_apart() {
		assert!(chooses_collector("-XX:+UseZGC"));
		assert!(chooses_collector("-XX:+UseShenandoahGC"));
		assert!(chooses_collector("-XX:+UseG1GC"));
		assert!(!chooses_collector("-XX:+UseStringDeduplication"));
		assert!(!chooses_collector("-XX:MaxGCPauseMillis=50"));
		assert!(!chooses_collector("-Xmx4G"));
	}
}

//! The mods that come with each way to play, fetched from Modrinth for the exact game version.
//!
//! The list follows the mainstream Fabric performance packs (Fabulously Optimized and friends):
//! Sodium, Lithium, `FerriteCore`, `ImmediatelyFast`, `EntityCulling`, Dynamic FPS and More Culling,
//! plus `AppleSkin` and Mod Menu. 霧宿：追放 brings its own minimap and grid inventory, so with it
//! no minimap or inventory mods are added; other versions get Xaero's maps, Jade and Mouse Tweaks.
//!
//! The newest build of each is taken unless the set would not load: a mod can refuse another's
//! build (Sodium 0.9.3 refused every Iris out for 26.3 the day it came out). The jars say so in
//! their `fabric.mod.json`; [`settle`] reads them and searches combinations of alternative builds.

#[path = "compat.rs"]
mod compat;

use crate::net::{self, Download};
use crate::presets::Settings;
use anyhow::{bail, Result};
use futures::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::path::Path;

/// Modrinth's API.
const API: &str = "https://api.modrinth.com/v2";

/// The mod nearly every other one needs, 霧宿 too.
pub const API_MOD: &str = "fabric-api";
/// Mods every instance gets (when Modrinth has a build for the version).
const CORE: &[&str] = &[
	API_MOD,
	"sodium",
	"sodium-extra",
	"reeses-sodium-options",
	"lithium",
	"ferrite-core",
	"immediatelyfast",
	"entityculling",
	"dynamic-fps",
	"moreculling",
	"appleskin",
	"modmenu",
];
/// For ordinary play on other versions: maps and quality-of-life the Mistinn mod replaces.
const PLAIN_EXTRAS: &[&str] = &["xaeros-minimap", "xaeros-world-map", "jade", "mouse-tweaks"];
/// The relay that opens a 霧宿 room to friends anywhere (e4mc, MIT): the room's invite carries the
/// address it hands out, so nobody has to forward a port.
const RELAY_MOD: &str = "e4mc";
/// The mod that runs shader packs.
const SHADER_MOD: &str = "iris";
/// The shader pack used on the strongest graphics cards, from Modrinth. Exile fits its own blocks to it
/// in memory, without changing the pack.
const SHADER_PACK: &str = "complementary-reimagined";
/// The start of the pack's file names, to find the one already there when Modrinth cannot be reached.
const SHADER_FILE: &str = "ComplementaryReimagined_";

/// A mod or pack chosen for a version: which build, and where to get it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resolved {
	pub slug: String,
	pub title: String,
	pub version: String,
	pub file: String,
	pub url: String,
	pub sha1: Option<String>,
}

/// Everything an instance gets for one way to play.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
	pub mods: Vec<Resolved>,
	pub shader: Option<Resolved>,
	/// Mods in the list that have no build for this version.
	pub missing: Vec<String>,
	/// Mods stepped back to an older build so the set loads, and why.
	pub notes: Vec<String>,
}

/// One mod and every build of it for the game version, newest release first; `at` is the one taken.
struct Choice {
	slug: String,
	options: Vec<(Value, Value)>,
	at: usize,
}

/// The Modrinth projects an instance wants, by slug, for this way to play.
pub fn wanted(mistinn: bool, settings: &Settings) -> Vec<&'static str> {
	let mut list: Vec<&'static str> = CORE.to_vec();
	if mistinn {
		list.push(RELAY_MOD);
	} else {
		list.extend_from_slice(PLAIN_EXTRAS);
	}
	if settings.shaders {
		list.push(SHADER_MOD);
	}
	list
}

/// Everything Modrinth has of the mods an instance wants and of the mods those require, asked for all at once: one
/// after another, a start spent its first seconds waiting for each answer in turn.
#[derive(Default)]
pub struct Builds {
	/// The builds of each project, by the name it was asked for.
	projects: HashMap<String, Vec<(Value, Value)>>,
	/// The name each project was asked for, by its Modrinth id: a mod is wanted by name and required by id.
	names: HashMap<String, String>,
	/// The shader pack, for the way to play that has one.
	shader: Option<Resolved>,
}

impl Builds {
	/// The name a project goes by here, whether it is given by name or by id.
	fn name<'a>(&'a self, project: &'a str) -> &'a str {
		self.names.get(project).map_or(project, String::as_str)
	}

	/// Takes in the builds found for the projects of one round, and gives the projects they require that nobody has
	/// asked for yet.
	fn take(&mut self, round: Vec<String>, found: Vec<Vec<(Value, Value)>>) -> Vec<String> {
		let mut wanted: Vec<String> = vec![];
		for (project, options) in round.into_iter().zip(found) {
			if let Some((newest, _)) = options.first() {
				if let Some(id) = newest.get("project_id").and_then(|p| p.as_str()) {
					self.names.entry(id.to_string()).or_insert_with(|| project.clone());
				}
				wanted.extend(required(newest));
			}
			self.projects.insert(project, options);
		}
		let mut once = HashSet::new();
		wanted.retain(|p| !self.projects.contains_key(self.name(p)) && once.insert(p.clone()));
		wanted
	}
}

/// The ids of the projects a build requires.
fn required(version: &Value) -> Vec<String> {
	version
		.get("dependencies")
		.and_then(|d| d.as_array())
		.into_iter()
		.flatten()
		.filter(|dep| dep.get("dependency_type").and_then(|t| t.as_str()) == Some("required"))
		.filter_map(|dep| dep.get("project_id").and_then(|p| p.as_str()).map(String::from))
		.collect()
}

/// Asks Modrinth for the builds of every wanted mod for the game version, and then of every mod those require.
pub async fn look_up(game_version: &str, mistinn: bool, settings: &Settings) -> Builds {
	let mods = async {
		let mut builds = Builds::default();
		let mut round: Vec<String> = wanted(mistinn, settings).iter().map(std::string::ToString::to_string).collect();
		while !round.is_empty() {
			let found = join_all(round.iter().map(|project| candidates(project, game_version, "fabric"))).await;
			round = builds.take(round, found);
		}
		builds
	};
	let shader = async {
		if !settings.shaders {
			return None;
		}
		latest(SHADER_PACK, game_version, "iris")
			.await
			.ok()
			.flatten()
			.map(|(v, f)| resolved(SHADER_PACK, &v, &f))
			.filter(|r| safe_file_name(&r.file) && r.file.starts_with(SHADER_FILE) && !r.url.is_empty())
	};
	let (mut builds, shader) = tokio::join!(mods, shader);
	builds.shader = shader;
	builds
}

/// Every build of a project for the game version with its main file: releases newest first, then
/// betas, then alphas.
async fn candidates(project: &str, game_version: &str, loader: &str) -> Vec<(Value, Value)> {
	let url = format!("{API}/project/{project}/version?loaders=%5B%22{loader}%22%5D&game_versions=%5B%22{game_version}%22%5D");
	let mut answer = net::remembered(&url).await;
	if answer.is_err() {
		// a mod nobody answered for is left out of the game, so one lost answer is asked for again
		tokio::time::sleep(std::time::Duration::from_millis(400)).await;
		answer = net::remembered(&url).await;
	}
	let Ok(versions) = answer else {
		return vec![];
	};
	let list = versions.as_array().cloned().unwrap_or_default();
	let mut out = vec![];
	for kind in ["release", "beta", "alpha"] {
		for version in list.iter().filter(|v| v.get("version_type").and_then(|t| t.as_str()) == Some(kind)) {
			let file = version
				.get("files")
				.and_then(|f| f.as_array())
				.and_then(|files| {
					files
						.iter()
						.find(|f| f.get("primary").and_then(serde_json::Value::as_bool).unwrap_or(false))
						.or_else(|| files.first())
				})
				.cloned();
			if let Some(file) = file.filter(|f| f.get("filename").and_then(|n| n.as_str()).is_some_and(safe_file_name)) {
				out.push((version.clone(), file));
			}
		}
	}
	out
}

/// A project's newest build for a game version and loader, preferring releases; `None` when there
/// is none.
async fn latest(project: &str, game_version: &str, loader: &str) -> Result<Option<(Value, Value)>> {
	let url = format!("{API}/project/{project}/version?loaders=%5B%22{loader}%22%5D&game_versions=%5B%22{game_version}%22%5D");
	let Ok(versions) = net::remembered(&url).await else {
		return Ok(None);
	};
	let list = versions.as_array().cloned().unwrap_or_default();
	// prefer a release, then a beta, then anything
	let pick = ["release", "beta", "alpha"]
		.iter()
		.find_map(|kind| list.iter().find(|v| v.get("version_type").and_then(|t| t.as_str()) == Some(kind)))
		.cloned();
	let Some(version) = pick else { return Ok(None) };
	let file = version
		.get("files")
		.and_then(|f| f.as_array())
		.and_then(|files| {
			files
				.iter()
				.find(|f| f.get("primary").and_then(serde_json::Value::as_bool).unwrap_or(false))
				.or_else(|| files.first())
		})
		.cloned();
	Ok(file.map(|f| (version, f)))
}

/// A file name the launcher may write or delete inside an instance folder: one plain name ending in .jar
/// or .zip, no folders, no "..". Names come from Modrinth and from the launcher's own lock file, and neither
/// should be able to reach outside the folder.
pub fn safe_file_name(name: &str) -> bool {
	let plain = Path::new(name).file_name().is_some_and(|n| n == std::ffi::OsStr::new(name));
	let archive = Path::new(name)
		.extension()
		.is_some_and(|e| e.eq_ignore_ascii_case("jar") || e.eq_ignore_ascii_case("zip"));
	plain && !name.contains(['/', '\\', ':']) && !name.starts_with('.') && archive
}

/// A Modrinth version and its file, as a [`Resolved`] download.
fn resolved(slug: &str, version: &Value, file: &Value) -> Resolved {
	Resolved {
		slug: slug.to_string(),
		title: version.get("name").and_then(|n| n.as_str()).unwrap_or(slug).to_string(),
		version: version
			.get("version_number")
			.and_then(|n| n.as_str())
			.unwrap_or_default()
			.to_string(),
		file: file.get("filename").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
		url: file.get("url").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
		sha1: file.pointer("/hashes/sha1").and_then(|n| n.as_str()).map(String::from),
	}
}

/// Picks a build of every wanted mod, and of each mod they require, out of what [`look_up`] found: the
/// newest, stepped back where the set would not load together (the bundled jars included). Jars
/// read for the check are kept in `cache` for [`install`].
pub async fn resolve(mistinn: bool, settings: &Settings, builds: &Builds, cache: &Path, bundled: &[std::path::PathBuf]) -> Result<Plan> {
	let mut queue: Vec<String> = wanted(mistinn, settings).iter().map(std::string::ToString::to_string).collect();
	let mut seen: HashSet<String> = HashSet::new();
	let mut seen_ids: HashSet<String> = HashSet::new();
	let mut choices: Vec<Choice> = vec![];
	let mut missing = vec![];
	while let Some(project) = queue.pop() {
		if !seen.insert(project.clone()) {
			continue;
		}
		let options = builds.projects.get(&project).cloned().unwrap_or_default();
		let Some((version, _)) = options.first() else {
			missing.push(project);
			continue;
		};
		let id = version.get("project_id").and_then(|p| p.as_str()).unwrap_or_default().to_string();
		if !seen_ids.insert(id) {
			continue;
		}
		queue.extend(required(version).iter().map(|id| builds.name(id).to_string()));
		choices.push(Choice {
			slug: project,
			options,
			at: 0,
		});
	}
	let notes = settle(&mut choices, cache, bundled).await?;
	let mut mods: Vec<Resolved> = choices
		.iter()
		.map(|c| resolved(&c.slug, &c.options[c.at].0, &c.options[c.at].1))
		.collect();
	mods.sort_by(|a, b| a.file.cmp(&b.file));
	Ok(Plan {
		mods,
		shader: builds.shader.clone(),
		missing,
		notes,
	})
}

/// The Complementary pack already in `folder` that was put there last, for when Modrinth cannot be reached.
fn kept_pack(folder: &Path) -> Option<String> {
	std::fs::read_dir(folder)
		.ok()?
		.flatten()
		.filter_map(|entry| {
			let name = entry.file_name().to_string_lossy().to_string();
			let when = entry.metadata().and_then(|m| m.modified()).ok()?;
			let zip = Path::new(&name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
			(name.starts_with(SHADER_FILE) && zip && safe_file_name(&name)).then_some((when, name))
		})
		.max()
		.map(|(_, name)| name)
}

/// Where a mod's jar is kept between the check and the install.
fn cached(cache: &Path, file: &Value) -> Option<std::path::PathBuf> {
	let name = file.get("filename")?.as_str()?;
	safe_file_name(name).then(|| cache.join(name))
}

/// The jar of one build, from the cache or downloaded into it.
async fn jar(cache: &Path, file: &Value) -> Option<Vec<u8>> {
	let path = cached(cache, file)?;
	let sha1 = file.pointer("/hashes/sha1").and_then(|n| n.as_str()).map(String::from);
	let item = Download {
		url: file.get("url")?.as_str()?.to_string(),
		path: path.clone(),
		sha1,
	};
	net::fetch_all(vec![item], |_, _| {}).await.ok()?;
	std::fs::read(&path).ok()
}

/// Tries changing either side of a conflict, starting with combinations that move the fewest
/// steps down the candidate lists. Only returns a selection after it has passed the check.
async fn settle(choices: &mut [Choice], cache: &Path, bundled: &[std::path::PathBuf]) -> Result<Vec<String>> {
	let fixed: Vec<compat::Manifest> = bundled
		.iter()
		.filter_map(|p| std::fs::read(p).ok())
		.filter_map(|b| compat::manifest(&b))
		.collect();
	let initial = vec![0; choices.len()];
	let mut pending = VecDeque::from([initial.clone()]);
	let mut seen = HashSet::from([initial]);
	let mut manifests = HashMap::new();
	let mut first_conflict = String::new();
	let mut unreadable = None;
	// Reuse each checked jar and cap the search so a broken catalogue cannot keep a launch waiting indefinitely
	for _ in 0..512 {
		let Some(selected) = pending.pop_front() else { break };
		let mut set = fixed.clone();
		let mut owner = vec![None; fixed.len()];
		let mut unchecked = None;
		for (i, (&at, choice)) in selected.iter().zip(choices.iter()).enumerate() {
			let file = &choice.options[at].1;
			if let std::collections::hash_map::Entry::Vacant(entry) = manifests.entry((i, at)) {
				entry.insert(jar(cache, file).await.and_then(|b| compat::manifest(&b)));
			}
			let Some(manifest) = &manifests[&(i, at)] else {
				unreadable.get_or_insert_with(|| file["filename"].as_str().unwrap_or(&choice.slug).to_string());
				unchecked = Some(i);
				break;
			};
			set.push(manifest.clone());
			owner.push(Some(i));
		}
		let alternatives = if let Some(i) = unchecked {
			[Some(i), None]
		} else if let Some(conflict) = compat::conflicts(&set).first() {
			let (first, second) = match *conflict {
				compat::Conflict::Breaks { r#mod, other } | compat::Conflict::Needs { r#mod, other } => (r#mod, other),
			};
			if first_conflict.is_empty() {
				let (a, b) = (&set[first], &set[second]);
				first_conflict = format!("{} {} / {} {}", a.id, a.version, b.id, b.version);
			}
			// This pair still conflicts if neither of its builds changes
			[owner[first], owner[second]]
		} else {
			let mut notes = vec![];
			for (i, (choice, at)) in choices.iter_mut().zip(selected).enumerate() {
				choice.at = at;
				if at > 0 {
					let manifest = &set[fixed.len() + i];
					notes.push(format!("using {} {} for mod compatibility", manifest.id, manifest.version));
				}
			}
			return Ok(notes);
		};
		for i in alternatives.into_iter().flatten() {
			let mut next = selected.clone();
			next[i] += 1;
			if next[i] < choices[i].options.len() && seen.insert(next.clone()) {
				pending.push_back(next);
			}
		}
	}
	if let Some(file) = unreadable {
		bail!("在搜尋範圍內找不到相容的 Fabric 模組組合。無法驗證模組檔案：{file}");
	}
	bail!("在搜尋範圍內找不到相容的 Fabric 模組組合。發現版本衝突：{first_conflict}");
}

/// The file in an instance that lists the mods the launcher put there.
const LOCK: &str = "mistinn-managed.json";

/// Puts the plan's mods into the instance: downloads what is new, removes mods this launcher put
/// there earlier that are no longer wanted, and leaves the player's own mods alone.
pub async fn install(
	plan: &Plan,
	game_dir: &Path,
	cache: &Path,
	bundled: &[std::path::PathBuf],
	progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> Result<()> {
	let mods_dir = game_dir.join("mods");
	std::fs::create_dir_all(&mods_dir)?;
	// the jars the compatibility check already fetched need not be fetched again
	for m in &plan.mods {
		let target = mods_dir.join(&m.file);
		let kept = cache.join(&m.file);
		if !target.exists() && kept.exists() && safe_file_name(&m.file) {
			let _ = std::fs::copy(&kept, &target);
		}
	}
	let lock = game_dir.join(LOCK);
	let previous: Vec<String> = std::fs::read_to_string(&lock)
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok())
		.unwrap_or_default();

	let mut now: Vec<String> = plan.mods.iter().map(|m| m.file.clone()).collect();
	for jar in bundled {
		if let Some(name) = jar.file_name() {
			std::fs::copy(jar, mods_dir.join(name))?;
			now.push(name.to_string_lossy().to_string());
		}
	}
	for old in previous.iter().filter(|f| !now.contains(f) && safe_file_name(f)) {
		let _ = std::fs::remove_file(mods_dir.join(old));
	}
	let downloads: Vec<Download> = plan
		.mods
		.iter()
		.map(|m| Download {
			url: m.url.clone(),
			path: mods_dir.join(&m.file),
			sha1: m.sha1.clone(),
		})
		.collect();
	net::fetch_all(downloads, progress).await?;
	// the shader pack, checked against Modrinth's SHA-1; when it cannot be had (no network, Modrinth not
	// answering) the one already there is kept, and with none the game still starts, shaders off
	let packs = game_dir.join("shaderpacks");
	let mut shader: Option<String> = None;
	if let Some(offered) = &plan.shader {
		std::fs::create_dir_all(&packs)?;
		let pack = Download {
			url: offered.url.clone(),
			path: packs.join(&offered.file),
			sha1: offered.sha1.clone(),
		};
		if net::fetch_all(vec![pack], |_, _| {}).await.is_ok() {
			shader = Some(offered.file.clone());
		}
	}
	if shader.is_none() && plan.mods.iter().any(|m| m.slug == SHADER_MOD) {
		shader = kept_pack(&packs);
	}
	std::fs::write(&lock, serde_json::to_string_pretty(&now)?)?;
	// the check's cache keeps only the builds now in use
	if let Ok(entries) = std::fs::read_dir(cache) {
		for entry in entries.flatten() {
			let name = entry.file_name().to_string_lossy().to_string();
			if safe_file_name(&name) && !plan.mods.iter().any(|m| m.file == name) {
				let _ = std::fs::remove_file(entry.path());
			}
		}
	}

	// Iris, shaders on with the downloaded pack, or off
	if plan.mods.iter().any(|m| m.slug == SHADER_MOD) || game_dir.join("config/iris.properties").exists() {
		let mut text = String::from("# managed by Mistinn Launcher\n");
		match shader {
			Some(pack) => {
				let _ = write!(text, "enableShaders=true\nshaderPack={pack}\n");
			}
			None => text.push_str("enableShaders=false\n"),
		}
		std::fs::create_dir_all(game_dir.join("config"))?;
		std::fs::write(game_dir.join("config/iris.properties"), text)?;
	}
	Ok(())
}

/// Puts the relay mod into an instance that gets none of the launcher's other mods (the frostsilver
/// edition's): its newest build for `loader`, and the build this launcher put there before taken out
/// once it is another. Returns the file's name, or `None` when Modrinth has no build to offer or
/// cannot be reached, in which case whatever is there stays.
pub async fn install_relay(game_version: &str, loader: &str, game_dir: &Path) -> Result<Option<String>> {
	let Some((version, file)) = latest(RELAY_MOD, game_version, loader).await? else {
		return Ok(None);
	};
	let relay = resolved(RELAY_MOD, &version, &file);
	if !safe_file_name(&relay.file) || relay.url.is_empty() {
		return Ok(None);
	}
	let mods_dir = game_dir.join("mods");
	std::fs::create_dir_all(&mods_dir)?;
	let lock = game_dir.join(LOCK);
	let previous: Vec<String> = std::fs::read_to_string(&lock)
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok())
		.unwrap_or_default();
	for old in previous.iter().filter(|f| **f != relay.file && safe_file_name(f)) {
		let _ = std::fs::remove_file(mods_dir.join(old));
	}
	net::fetch_all(
		vec![Download {
			url: relay.url.clone(),
			path: mods_dir.join(&relay.file),
			sha1: relay.sha1.clone(),
		}],
		|_, _| {},
	)
	.await?;
	std::fs::write(&lock, serde_json::to_string_pretty(&[&relay.file])?)?;
	Ok(Some(relay.file))
}

/// Takes the launcher's own mods out of an instance and puts none in: the jars it put there earlier go, and
/// what the player put there stays. For a version played with the player's own mods only.
pub fn clear(game_dir: &Path, cache: &Path) -> Result<()> {
	let mods_dir = game_dir.join("mods");
	std::fs::create_dir_all(&mods_dir)?;
	let lock = game_dir.join(LOCK);
	let previous: Vec<String> = std::fs::read_to_string(&lock)
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok())
		.unwrap_or_default();
	for old in previous.iter().filter(|f| safe_file_name(f)) {
		let _ = std::fs::remove_file(mods_dir.join(old));
	}
	if lock.exists() {
		std::fs::write(&lock, "[]")?;
	}
	if let Ok(entries) = std::fs::read_dir(cache) {
		for entry in entries.flatten() {
			if safe_file_name(&entry.file_name().to_string_lossy()) {
				let _ = std::fs::remove_file(entry.path());
			}
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	/// A project's candidate jars, in the same order as the Modrinth lookup.
	fn cached_choices(cache: &Path, slug: &str, versions: &[(&str, Value)]) -> Choice {
		let options = versions
			.iter()
			.map(|(version, depends)| {
				let name = format!("{slug}-{version}.jar");
				let mut jar = zip::ZipWriter::new(std::fs::File::create(cache.join(&name)).unwrap());
				jar.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
				serde_json::to_writer(&mut jar, &json!({"id": slug, "version": version, "depends": depends})).unwrap();
				jar.finish().unwrap();
				(json!({"version_number": version}), json!({"filename": name, "url": ""}))
			})
			.collect();
		Choice {
			slug: slug.into(),
			options,
			at: 0,
		}
	}

	#[tokio::test]
	async fn both_sodium_addons_can_keep_their_newest_build() {
		let cache = std::env::temp_dir().join(format!("mistinn-sodium-set-{}", std::process::id()));
		std::fs::create_dir_all(&cache).unwrap();
		let mut choices = [
			cached_choices(
				&cache,
				"reeses-sodium-options",
				&[
					("2.2.6", json!({"sodium": "=0.9.3+mc26.3"})),
					("2.2.5", json!({"sodium": "=0.9.2+mc26.3"})),
				],
			),
			cached_choices(
				&cache,
				"sodium-extra",
				&[
					("0.9.6", json!({"sodium": "0.9.3+mc26.3"})),
					("0.9.5", json!({"sodium": "0.9.2+mc26.3"})),
				],
			),
			cached_choices(
				&cache,
				"sodium",
				&[
					("0.9.4+mc26.3", json!({})),
					("0.9.3+mc26.3", json!({})),
					("0.9.2+mc26.3", json!({})),
				],
			),
		];
		settle(&mut choices, &cache, &[]).await.unwrap();
		assert_eq!(choices.map(|choice| choice.at), [0, 0, 1]);
	}

	#[tokio::test]
	async fn an_unresolvable_conflict_does_not_produce_an_install_plan() {
		let cache = std::env::temp_dir().join(format!("mistinn-conflicting-set-{}", std::process::id()));
		std::fs::create_dir_all(&cache).unwrap();
		let mut choices = [
			cached_choices(&cache, "sodium-extra", &[("0.9.6", json!({"sodium": "0.9.3+mc26.3"}))]),
			cached_choices(&cache, "sodium", &[("0.9.2+mc26.3", json!({}))]),
		];
		let error = settle(&mut choices, &cache, &[]).await.unwrap_err().to_string();
		assert!(error.contains("sodium-extra 0.9.6 / sodium 0.9.2+mc26.3"), "{error}");
	}

	#[tokio::test]
	async fn an_unreadable_candidate_does_not_hide_a_conflict() {
		let cache = std::env::temp_dir().join(format!("mistinn-unreadable-set-{}", std::process::id()));
		std::fs::create_dir_all(&cache).unwrap();
		let mut choices = [
			cached_choices(
				&cache,
				"sodium-extra",
				&[
					("0.9.6", json!({"sodium": "0.9.2"})),
					("0.9.5", json!({"sodium": "0.9.2"})),
					("0.9.4", json!({"sodium": "0.9.3"})),
				],
			),
			cached_choices(&cache, "sodium", &[("0.9.3", json!({})), ("0.9.2", json!({}))]),
		];
		std::fs::write(cache.join("sodium-0.9.2.jar"), b"broken jar").unwrap();
		settle(&mut choices, &cache, &[]).await.unwrap();
		assert_eq!(choices.map(|choice| choice.at), [2, 0]);
	}

	#[test]
	fn clearing_takes_out_only_what_the_launcher_put_in() {
		let dir = std::env::temp_dir().join(format!("mistinn-pack-clear-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		let (mods, cache) = (dir.join("mods"), dir.join(".mistinn-mods"));
		std::fs::create_dir_all(&mods).unwrap();
		std::fs::create_dir_all(&cache).unwrap();
		for name in ["sodium.jar", "jade.jar", "my-own.jar"] {
			std::fs::write(mods.join(name), b"jar").unwrap();
		}
		std::fs::write(cache.join("sodium.jar"), b"jar").unwrap();
		std::fs::write(dir.join(LOCK), r#"["sodium.jar", "jade.jar", "../my-own.jar"]"#).unwrap();
		clear(&dir, &cache).unwrap();
		assert!(!mods.join("sodium.jar").exists());
		assert!(!mods.join("jade.jar").exists());
		assert!(mods.join("my-own.jar").exists());
		assert!(!cache.join("sodium.jar").exists());
		assert_eq!(std::fs::read_to_string(dir.join(LOCK)).unwrap(), "[]");
		// a second time, and in a folder the launcher never filled, it is nothing
		clear(&dir, &cache).unwrap();
		assert!(mods.join("my-own.jar").exists());
		let _ = std::fs::remove_dir_all(&dir);
	}

	/// Against Modrinth itself (run with `cargo test -- --ignored`): the 26.3 set with shaders
	/// must be one Fabric Loader will start, whatever was released today.
	#[tokio::test]
	#[ignore = "reaches Modrinth over the network"]
	async fn the_live_set_for_26_3_loads_together() {
		let settings = crate::presets::Settings {
			preset: crate::presets::Preset::Ultra,
			memory_mb: 8192,
			render_distance: 12,
			simulation_distance: 8,
			graphics: "fancy",
			particles: 0,
			clouds: "fancy",
			biome_blend: 2,
			mipmaps: 4,
			entity_distance: 1.0,
			max_fps: 120,
			shaders: true,
		};
		let cache = std::env::temp_dir().join("mistinn-compat-check");
		std::fs::create_dir_all(&cache).unwrap();
		let builds = look_up("26.3", true, &settings).await;
		let plan = resolve(true, &settings, &builds, &cache, &[]).await.unwrap();
		for note in &plan.notes {
			println!("note: {note}");
		}
		for m in &plan.mods {
			println!("{} {}", m.slug, m.version);
		}
		let set: Vec<compat::Manifest> = plan
			.mods
			.iter()
			.filter_map(|m| std::fs::read(cache.join(&m.file)).ok())
			.filter_map(|b| compat::manifest(&b))
			.collect();
		assert_eq!(set.len(), plan.mods.len());
		assert_eq!(compat::conflicts(&set), vec![]);
	}

	/// One build of a project as Modrinth tells it: its id, and the ids of what it requires and what it only suggests.
	fn told(id: &str, requires: &[&str], suggests: &[&str]) -> Vec<(Value, Value)> {
		let dependencies: Vec<Value> = requires
			.iter()
			.map(|p| json!({"dependency_type": "required", "project_id": p}))
			.chain(suggests.iter().map(|p| json!({"dependency_type": "optional", "project_id": p})))
			.collect();
		let file = json!({"filename": format!("{id}.jar"), "url": ""});
		vec![(json!({"project_id": id, "version_number": "1", "dependencies": dependencies}), file)]
	}

	#[test]
	fn only_what_nobody_asked_for_yet_is_asked_for_next() {
		let mut builds = Builds::default();
		let round = ["fabric-api", "modmenu", "appleskin", "nowhere"].map(String::from).to_vec();
		let found = vec![
			told("idFabric", &[], &[]),
			told("idMenu", &["idFabric", "idText"], &["idOther"]),
			told("idApple", &["idText", "idFabric"], &[]),
			vec![],
		];
		// both need the text mod, and it is asked for once; the Fabric API is here already, under its name
		let next = builds.take(round, found);
		assert_eq!(next, vec!["idText".to_string()]);
		let next = builds.take(next, vec![told("idText", &["idFabric"], &[])]);
		assert_eq!(next, Vec::<String>::new());
		assert_eq!(builds.name("idFabric"), "fabric-api");
		assert_eq!(builds.name("idText"), "idText");
		assert_eq!(builds.projects["nowhere"], vec![]);
	}

	#[tokio::test]
	async fn each_mod_is_picked_once_under_the_name_it_was_wanted_by() {
		let cache = std::env::temp_dir().join(format!("mistinn-pick-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&cache);
		std::fs::create_dir_all(&cache).unwrap();
		for id in ["idFabric", "idMenu", "idText"] {
			let mut jar = zip::ZipWriter::new(std::fs::File::create(cache.join(format!("{id}.jar"))).unwrap());
			jar.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
			serde_json::to_writer(&mut jar, &json!({"id": id.to_lowercase(), "version": "1.0.0"})).unwrap();
			jar.finish().unwrap();
		}
		let mut builds = Builds::default();
		let round = ["fabric-api", "modmenu"].map(String::from).to_vec();
		let next = builds.take(
			round,
			vec![told("idFabric", &[], &[]), told("idMenu", &["idFabric", "idText"], &[])],
		);
		builds.take(next, vec![told("idText", &["idFabric"], &[])]);
		let hw = crate::hardware::Hardware {
			ram_mb: 16384,
			threads: 8,
			cpu: String::new(),
			gpu: String::new(),
			vram_mb: 4096,
			gpu_class: "mid",
		};
		let settings = crate::presets::settings(crate::presets::Preset::Smooth, &hw);
		let plan = resolve(true, &settings, &builds, &cache, &[]).await.unwrap();
		let slugs: Vec<&str> = plan.mods.iter().map(|m| m.slug.as_str()).collect();
		assert_eq!(slugs, vec!["fabric-api", "modmenu", "idText"]);
		assert!(plan.missing.contains(&"sodium".to_string()));
		let _ = std::fs::remove_dir_all(&cache);
	}

	#[test]
	fn the_kept_pack_is_the_newest_complementary_zip() {
		let folder = std::env::temp_dir().join(format!("mistinn-kept-pack-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&folder);
		std::fs::create_dir_all(&folder).unwrap();
		assert_eq!(kept_pack(&folder), None);
		std::fs::write(folder.join("Meridian-0.3.0.zip"), b"x").unwrap();
		std::fs::write(folder.join("ComplementaryReimagined_r5.10.zip"), b"x").unwrap();
		std::thread::sleep(std::time::Duration::from_millis(50));
		std::fs::write(folder.join("ComplementaryReimagined_r5.10.1.zip"), b"x").unwrap();
		assert_eq!(kept_pack(&folder).as_deref(), Some("ComplementaryReimagined_r5.10.1.zip"));
		let _ = std::fs::remove_dir_all(&folder);
	}

	#[test]
	fn only_plain_jar_and_zip_names_are_safe() {
		assert!(safe_file_name("sodium-fabric-0.9.2+mc26.3.jar"));
		assert!(safe_file_name("ComplementaryReimagined_r5.10.1.zip"));
		for bad in [
			"../evil.jar",
			"..\\evil.jar",
			"sub/mod.jar",
			"C:evil.jar",
			".hidden.jar",
			"mod.exe",
			"",
		] {
			assert!(!safe_file_name(bad), "{bad}");
		}
	}
}

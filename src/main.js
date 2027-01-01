/**
 * 霧宿啟動器 front end. Talks to the Rust side through Tauri's global API; when opened in a plain
 * browser (design checks), a small stand-in answers with sample data.
 */

import { edition, initEditions } from "./editions.js";
import { initLibrary, loadShots, loadWorlds } from "./library.js";
import { initWardrobe, openWardrobe, wardrobeFor } from "./wardrobe.js";

const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : mockInvoke;
const listen = tauri ? tauri.event.listen : () => Promise.resolve();

const $ = (id) => document.getElementById(id);
const PRESET_NAMES = { smooth: "流暢", normal: "普通", ultra: "超高" };
const GRAPHICS = { fast: "流暢畫質", fancy: "精緻畫質", fabulous: "極致畫質" };
const STAGES = {
	version: "讀取版本資訊",
	java: "準備 Java",
	libraries: "下載函式庫",
	assets: "下載遊戲資源",
	mods: "安裝模組",
	backup: "備份世界",
	start: "啟動遊戲",
	loading: "遊戲載入中",
	ready: "遊戲已開啟，啟動器先退到一旁",
};

/** The panels that open in the same place, of which one shows at a time. */
const SHEETS = ["log", "advanced", "worlds", "shots"];

/** Opens one panel and closes the others, or closes it when it was open. */
function toggleSheet(id) {
	const opening = $(id).hidden;
	for (const other of SHEETS) $(other).hidden = true;
	$(id).hidden = !opening;
	if (!opening) return;
	if (id === "worlds") loadWorlds();
	if (id === "shots") loadShots();
}

let state = null;
let preset = "normal";
let account = 0;
let accounts = [];
/** Whether a game is being started or is running. */
let busy = false;

/** Megabytes as gigabytes, for the hardware line and the presets. */
function gb(mb) {
	return (mb / 1024).toFixed(mb % 1024 === 0 ? 0 : 1) + " GB";
}

/** Draws the three ways to play, the chosen one checked. */
function renderPresets() {
	const box = $("presets");
	box.replaceChildren();
	for (const s of state.presets) {
		const button = document.createElement("button");
		button.className = "preset";
		button.setAttribute("role", "radio");
		button.setAttribute("aria-checked", String(s.preset === preset));
		const memory = state.advanced.memory_mb ? `記憶體 ${gb(state.advanced.memory_mb)}（自訂）` : `記憶體 ${gb(s.memory_mb)}`;
		// 森語 draws its own mist, and plays without a shader pack
		const shaders = s.shaders && edition() !== "woodland";
		const lines = [memory, `視距 ${s.render_distance} · ${GRAPHICS[s.graphics]}`, shaders ? "光影開啟" : "光影關閉"];
		button.innerHTML =
			`<span class="tag">${s.preset === state.recommended ? "建議" : ""}</span>` +
			`<span class="name">${PRESET_NAMES[s.preset]}</span>` +
			`<span class="detail">${lines.join("<br>")}</span>`;
		button.addEventListener("click", () => {
			preset = s.preset;
			renderPresets();
		});
		box.append(button);
	}
}

/**
 * An offline account needs one sign-in first: until then the form is shut and says why. Any account
 * in the list means this computer is past that, and it stays so.
 */
function renderOfflineGate() {
	if (!state) {
		return;
	}
	state.offline_open = state.offline_open || accounts.length > 0;
	$("offline-name").disabled = !state.offline_open;
	$("offline-add").disabled = !state.offline_open;
	$("offline-note").hidden = state.offline_open;
}

/** Draws the accounts, the chosen one marked, and keeps `list` as the current accounts. */
function renderAccounts(list) {
	accounts = list;
	renderOfflineGate();
	const box = $("accounts");
	box.replaceChildren();
	if (!list.length) {
		const empty = document.createElement("p");
		empty.className = "note";
		empty.textContent = "還沒有帳號。";
		box.append(empty);
	}
	list.forEach((a, i) => {
		const row = document.createElement("div");
		row.className = "account";
		row.setAttribute("role", "radio");
		row.setAttribute("aria-checked", String(i === account));
		row.tabIndex = 0;
		row.innerHTML =
			`<canvas class="face" width="8" height="8" aria-hidden="true"></canvas><span class="name"></span>` +
			`<button class="skin" title="${a.kind === "microsoft" ? "皮膚與披風" : "離線皮膚"}">${a.kind === "microsoft" ? "衣櫃" : "皮膚"}</button>` +
			`<span class="kind">${a.kind === "microsoft" ? "微軟" : "離線"}</span><button class="remove" title="移除">×</button>`;
		row.querySelector(".name").textContent = a.name;
		drawFace(row.querySelector(".face"), a.skin);
		row.querySelector(".skin").addEventListener("click", (e) => {
			e.stopPropagation();
			openWardrobe(wardrobeFor() === i ? -1 : i);
		});
		row.addEventListener("click", () => {
			account = i;
			renderAccounts(list);
		});
		row.querySelector(".remove").addEventListener("click", async (e) => {
			e.stopPropagation();
			const next = await invoke("remove_account", { index: i });
			account = 0;
			renderAccounts(next);
			openWardrobe(-1);
		});
		box.append(row);
	});
	$("play").disabled = busy || !list.length;
	$("continue").disabled = !list.length;
	const chosen = list[account];
	$("account-name").textContent = chosen ? chosen.name : "還沒有帳號";
	drawFace($("account-face"), chosen ? chosen.skin : null);
}

/** Draws a skin's face (with its hat layer) into an 8x8 canvas; the default face when none. */
function drawFace(canvas, dataUrl) {
	const g = canvas.getContext("2d");
	g.clearRect(0, 0, 8, 8);
	if (!dataUrl) {
		g.fillStyle = "#6b5b3a";
		g.fillRect(0, 0, 8, 8);
		g.fillStyle = "#2a2219";
		g.fillRect(2, 3, 1, 1);
		g.fillRect(5, 3, 1, 1);
		return;
	}
	const img = new Image();
	img.onload = () => {
		g.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8);
		g.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8);
	};
	img.src = dataUrl;
}

/** What a version other than 霧宿's is played with: the launcher's set of mods, or only the player's own. */
function renderVersionNote() {
	$("version-note-text").textContent = state.advanced.auto_mods
		? "此版本沒有支援《霧宿：追放》。會以一般模式遊玩，並加入小地圖、世界地圖等模組。"
		: "此版本沒有支援《霧宿：追放》。只裝 Fabric，模組用你自己放進模組資料夾的。";
}

/** Shows the note that a version other than 霧宿's plays without the mod, and the version's play time and backups. */
function onVersionChange() {
	const v = $("version").value;
	$("version-note").hidden = v === state.mistinn_version;
	renderVersionNote();
	loadInstance();
}

// ── Play time and world backups ───────────────────────────────────────

/** Seconds as hours and minutes, the way the play time line reads. */
function duration(seconds) {
	const hours = Math.floor(seconds / 3600);
	const minutes = Math.floor((seconds % 3600) / 60);
	if (hours) return `${hours} 小時 ${minutes} 分`;
	return minutes ? `${minutes} 分鐘` : "不到 1 分鐘";
}

/** How long ago a time (seconds since 1970) was, in words. */
function ago(seconds) {
	const passed = Math.max(0, Date.now() / 1000 - seconds);
	if (passed < 3600) return "剛剛";
	if (passed < 86400) return `${Math.floor(passed / 3600)} 小時前`;
	if (passed < 86400 * 30) return `${Math.floor(passed / 86400)} 天前`;
	return new Date(seconds * 1000).toLocaleDateString("zh-TW");
}

/** A time (seconds since 1970) as a short date and time. */
function when(seconds) {
	return new Date(seconds * 1000).toLocaleString("zh-TW", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

/** Reads the chosen version's play time and backups and shows them. */
async function loadInstance() {
	const version = $("version").value;
	try {
		renderInstance(await invoke("instance_info", { version, edition: edition() }));
	} catch {
		renderInstance(null);
	}
	loadWorlds();
	if (!$("shots").hidden) loadShots();
}

/** Shows a version's play time by the picker and its backups in the advanced settings. */
function renderInstance(info) {
	$("playtime").textContent = info && info.last_played ? `已玩 ${duration(info.played_seconds)} · ${ago(info.last_played)}` : "還沒玩過";
	const option = $("version").selectedOptions[0];
	const own = { woodland: "霧宿：森語" }[edition()];
	$("backups-title").textContent = `存檔備份 · ${own || (option ? option.textContent : "")}`;
	const box = $("backups");
	box.replaceChildren();
	const backups = info ? info.backups : [];
	if (!backups.length) {
		const empty = document.createElement("p");
		empty.className = "note";
		empty.textContent = "還沒有備份。開著備份出發一次，就會先存一份。";
		box.append(empty);
		return;
	}
	for (const b of backups) {
		const row = document.createElement("div");
		row.className = "backup";
		const label = document.createElement("span");
		label.textContent = when(b.time);
		const size = document.createElement("span");
		size.className = "size";
		size.textContent = b.size >= 1048576 ? `${(b.size / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b.size / 1024))} KB`;
		const restore = document.createElement("button");
		restore.className = "link";
		restore.type = "button";
		restore.textContent = "還原";
		// a restore replaces the worlds there now, so it takes a second click to confirm
		restore.addEventListener("click", async () => {
			if (restore.dataset.armed !== "yes") {
				restore.dataset.armed = "yes";
				restore.textContent = "確定還原？現在的世界會先備份";
				restore.classList.add("armed");
				return;
			}
			restore.disabled = true;
			restore.textContent = "還原中…";
			try {
				showError("");
				renderInstance(await invoke("restore_backup", { version: $("version").value, edition: edition(), name: b.name }));
				$("adv-note").textContent = `已還原 ${when(b.time)} 的世界。`;
			} catch (e) {
				showError(String(e));
				loadInstance();
			}
		});
		row.append(label, size, restore);
		box.append(row);
	}
}

// ── Advanced settings ─────────────────────────────────────────────────

/** Fills the advanced settings form from the saved settings. */
function renderAdvanced() {
	const a = state.advanced;
	$("adv-memory").value = a.memory_mb || "";
	$("adv-memory").max = state.max_memory_mb;
	$("adv-memory").min = 1024;
	const chosen = state.presets.find((p) => p.preset === preset);
	$("adv-memory-note").textContent =
		`留空時依遊玩模式（目前 ${chosen ? chosen.memory_mb : "?"} MB）。可設 1024 到 ${state.max_memory_mb} MB。`;
	$("adv-args").value = a.jvm_args;
	$("adv-java").value = a.java_path;
	$("adv-backups").checked = a.backups;
	$("adv-quiet-background").checked = a.quiet_background;
	$("adv-quiet-prompts").checked = a.quiet_prompts;
	$("adv-auto-mods").checked = a.auto_mods;
	renderVersionNote();
}

/** Saves the advanced settings form; the Rust side checks it and answers with what it kept. */
async function saveAdvanced(advanced) {
	const note = $("adv-note");
	note.classList.remove("warn");
	try {
		state.advanced = await invoke("save_advanced", { advanced });
		renderAdvanced();
		renderPresets();
		note.textContent = "已儲存，下次出發時套用。";
	} catch (e) {
		note.textContent = String(e);
		note.classList.add("warn");
	}
}

/** The advanced settings as the form shows them now. */
function advancedFromForm() {
	const memory = $("adv-memory").value.trim();
	return {
		memory_mb: memory ? Number(memory) : null,
		jvm_args: $("adv-args").value,
		java_path: $("adv-java").value,
		backups: $("adv-backups").checked,
		quiet_background: $("adv-quiet-background").checked,
		quiet_prompts: $("adv-quiet-prompts").checked,
		auto_mods: $("adv-auto-mods").checked,
	};
}

// ── Crashes and problem reports ───────────────────────────────────────

/** Shows what is known about a game that went wrong. */
function showCrash(outcome) {
	$("crash").hidden = false;
	const code = outcome.code === null || outcome.code === undefined ? "沒有結束代碼" : `結束代碼 ${outcome.code}`;
	$("crash-detail").textContent = outcome.crash_report
		? `遊戲留下了當機報告（${outcome.crash_report}），${code}。`
		: `沒有留下當機報告，${code}。通常是模組彼此不相容或 Java 設定有誤，可以看看下面最後幾行。`;
	$("crash-tail").textContent = outcome.tail.join("\n");
	$("crash-tail").hidden = !outcome.tail.length;
	$("crash-open").hidden = !outcome.crash_report;
	$("crash").scrollIntoView({ block: "nearest" });
}

/** Packs a problem report for the chosen version and shows where it went. */
async function exportReport() {
	try {
		showError("");
		const path = await invoke("export_report", { version: $("version").value, edition: edition() });
		$("progress").hidden = false;
		$("progress-text").textContent = `問題回報已存到 ${path}`;
	} catch (e) {
		showError(String(e));
	}
}

// ── News ──────────────────────────────────────────────────────────────

/** Appends text to an element with **bold** parts in bold, links and code marks reduced to their text. */
function appendInline(el, text) {
	const plain = text.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/`/g, "");
	plain.split("**").forEach((part, i) => {
		if (!part) return;
		if (i % 2) {
			const b = document.createElement("b");
			b.textContent = part;
			el.append(b);
		} else {
			el.append(part);
		}
	});
}

/** Turns release notes (Markdown) into headings, lists and paragraphs, as text only. */
function renderNotes(box, markdown) {
	box.replaceChildren();
	let list = null;
	for (const raw of markdown.split("\n")) {
		const line = raw.trim();
		if (!line) {
			list = null;
			continue;
		}
		const heading = line.match(/^#{1,6}\s+(.*)$/);
		const item = line.match(/^[-*]\s+(.*)$/);
		if (item) {
			if (!list) {
				list = document.createElement("ul");
				box.append(list);
			}
			const li = document.createElement("li");
			appendInline(li, item[1]);
			list.append(li);
			continue;
		}
		list = null;
		const el = document.createElement(heading ? "h3" : "p");
		appendInline(el, heading ? heading[1] : line);
		box.append(el);
	}
}

/** Shows one release in the news card. */
function showRelease(items, index) {
	const item = items[index];
	for (const [i, tab] of [...$("news-tabs").children].entries()) {
		tab.setAttribute("aria-selected", String(i === index));
	}
	const date = item.published ? new Date(item.published).toLocaleDateString("zh-TW") : "";
	const playing = edition() === "woodland" ? state.woodland_version : state.mod_version;
	const status = item.version === playing ? "目前使用的版本" : index === 0 ? "下次出發時自動更新" : "較舊的版本";
	$("news-meta").textContent = [item.title, date, status].filter(Boolean).join(" · ");
	renderNotes($("news-notes"), item.notes);
	$("news-notes").scrollTop = 0;
	$("news-open").onclick = () => invoke("open_news", { url: item.url }).catch((e) => showError(String(e)));
}

/** Collapses or opens the news card, remembering the choice in this browser. */
function setNewsOpen(open) {
	$("news-body").hidden = !open;
	$("news-toggle").textContent = open ? "收起" : "展開";
	$("news-toggle").setAttribute("aria-expanded", String(open));
	try {
		localStorage.setItem("news-open", open ? "1" : "0");
	} catch {
		// no storage (private window): the card simply opens next time
	}
}

/** The releases already read, by edition: switching back and forth asks GitHub once. */
const news = {};

/**
 * Shows the latest releases of the mod the edition plays. When GitHub cannot be reached nothing is shown, and 森語
 * has a word about itself in their place.
 */
async function loadNews() {
	const shown = edition();
	$("news").hidden = true;
	$("woodland-note").hidden = true;
	if (!news[shown]?.length) news[shown] = await invoke("mod_news", { edition: shown }).catch(() => []);
	const items = news[shown];
	// another edition was chosen while GitHub answered
	if (shown !== edition()) return;
	$("woodland-note").hidden = shown !== "woodland" || Boolean(items?.length);
	if (!items?.length) return;
	const tabs = $("news-tabs");
	tabs.replaceChildren();
	items.forEach((item, i) => {
		const tab = document.createElement("button");
		tab.type = "button";
		tab.className = "news-tab";
		tab.setAttribute("role", "tab");
		tab.textContent = item.version;
		tab.addEventListener("click", () => showRelease(items, i));
		tabs.append(tab);
	});
	showRelease(items, 0);
	let open = true;
	try {
		open = localStorage.getItem("news-open") !== "0";
	} catch {
		// no storage: open
	}
	setNewsOpen(open);
	$("news").hidden = false;
}

/** Shows an error under the play button, or hides it for an empty message. */
function showError(message) {
	$("error").hidden = !message;
	$("error").textContent = message || "";
}

/**
 * Starts the game with the chosen version, way to play and account, showing progress until it
 * closes. With an invite it starts 霧宿 and goes straight into the friend's room; with a world, into that world.
 */
async function play(invite, world) {
	busy = true;
	showError("");
	$("crash").hidden = true;
	$("play").disabled = true;
	$("continue").disabled = true;
	$("join-go").disabled = true;
	$("progress").hidden = false;
	$("progress-text").textContent = "準備中…";
	try {
		// 森語 plays the 霧宿 version only
		const version = invite || edition() !== "gilded" ? state.mistinn_version : $("version").value;
		const outcome = await invoke("play", {
			version,
			preset,
			account,
			invite: invite || null,
			edition: edition(),
			world: world || null,
		});
		if (outcome && outcome.crashed) {
			$("progress").hidden = true;
			showCrash(outcome);
		} else {
			$("progress-text").textContent = outcome ? `遊戲已關閉。這次玩了 ${duration(outcome.seconds)}。` : "遊戲已關閉。";
		}
	} catch (e) {
		showError(String(e));
		$("progress").hidden = true;
	} finally {
		busy = false;
		$("play").disabled = !accounts.length;
		$("continue").disabled = !accounts.length;
		checkInvite();
		loadInstance();
		refreshVersions();
	}
}

/** Reads again which mod versions are played, after a start may have fetched a newer one, and redraws the news with them. */
async function refreshVersions() {
	const now = await invoke("state").catch(() => null);
	if (!now) return;
	state.mod_version = now.mod_version;
	state.woodland_version = now.woodland_version;
	loadNews();
}

/** Reads the pasted invite: whose room it is, and whether this launcher's 霧宿 matches it. */
async function checkInvite() {
	const code = $("invite").value.trim();
	const note = $("invite-note");
	$("join-go").disabled = true;
	note.classList.remove("warn");
	if (!code) {
		note.textContent = "房主在遊戲裡按 Esc → 世界與連機 → 開放房間，會拿到一串邀請碼。";
		return;
	}
	try {
		const found = await invoke("check_invite", { code });
		if (found.version !== found.ours) {
			note.textContent = `房主用的是霧宿 ${found.version}，這個啟動器內建的是 ${found.ours}。兩邊要同一個版本才能一起玩。`;
			note.classList.add("warn");
			return;
		}
		note.textContent = found.relay ? `房主的房間（經由中繼）：${found.address}` : `房主的位址：${found.address}`;
		$("join-go").disabled = !accounts.length;
	} catch (e) {
		note.textContent = String(e);
		note.classList.add("warn");
	}
}

/** Puts text on the clipboard; answers whether it got there. */
async function copyText(text) {
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		// a window that may not write to the clipboard by itself: a hidden field and the old copy command
		const field = document.createElement("textarea");
		field.value = text;
		field.setAttribute("readonly", "");
		field.style.position = "fixed";
		field.style.opacity = "0";
		document.body.append(field);
		field.select();
		let done;
		try {
			done = document.execCommand("copy");
		} catch {
			done = false;
		}
		field.remove();
		return done;
	}
}

/** Copies the sign-in code and says so on the button for a moment. */
async function copyCode(text) {
	const button = $("ms-copy");
	button.textContent = (await copyText(text)) ? "已複製" : "複製失敗，請手動輸入";
	setTimeout(() => (button.textContent = "複製代碼"), 2000);
}

/** Runs a Microsoft sign-in: shows the code, waits for the player, adds the account. */
async function microsoftLogin() {
	showError("");
	try {
		const code = await invoke("microsoft_start");
		$("ms-code").hidden = false;
		$("ms-url").textContent = code.verification_uri;
		$("ms-user-code").textContent = code.user_code;
		$("ms-open").onclick = () => invoke("microsoft_open", { code }).catch((e) => showError(String(e)));
		$("ms-copy").textContent = "複製代碼";
		$("ms-copy").onclick = () => copyCode(code.user_code);
		// the code is put on the clipboard and the page opens by itself: the player pastes it there. The
		// address carries no code, because Microsoft turns away a sign-in that arrives with one filled in
		const copied = await copyText(code.user_code);
		const opened = await invoke("microsoft_open", { code }).then(
			() => true,
			() => false,
		);
		$("ms-how").textContent = opened
			? copied
				? "登入頁已在瀏覽器開啟，代碼已經複製好了，在頁面上貼上即可："
				: "登入頁已在瀏覽器開啟，請輸入代碼："
			: "請在瀏覽器開啟下面的網址，輸入代碼：";
		const list = await invoke("microsoft_finish", { code });
		$("ms-code").hidden = true;
		account = 0;
		renderAccounts(list);
		openWardrobe(-1);
	} catch (e) {
		$("ms-code").hidden = true;
		showError(String(e));
	}
}

/** Opens or closes the game settings card. */
function setSettingsOpen(open) {
	$("settings").hidden = !open;
	if (open) $("more-menu").hidden = true;
}

/** Opens or closes the menu by the play button. */
function setMenuOpen(open) {
	$("more-menu").hidden = !open;
	$("more").setAttribute("aria-expanded", String(open));
}

/** The window's own buttons, the frame being drawn by the page: minimise and close. */
function wireWindow() {
	const win = tauri ? tauri.window.getCurrentWindow() : null;
	$("win-min").addEventListener("click", () => win && win.minimize());
	$("win-close").addEventListener("click", () => (win ? win.close() : window.close()));
	$("open-settings").addEventListener("click", () => setSettingsOpen($("settings").hidden));
	$("account-pill").addEventListener("click", () => setSettingsOpen(true));
	$("menu-settings").addEventListener("click", () => setSettingsOpen(true));
	$("settings-close").addEventListener("click", () => setSettingsOpen(false));
	$("settings").addEventListener("click", (e) => {
		if (e.target === $("settings")) setSettingsOpen(false);
	});
	$("more").addEventListener("click", (e) => {
		e.stopPropagation();
		setMenuOpen($("more-menu").hidden);
	});
	$("more-menu").addEventListener("click", () => setMenuOpen(false));
	document.addEventListener("click", (e) => {
		if (!$("more-menu").hidden && !$("more-menu").contains(e.target)) setMenuOpen(false);
	});
	document.addEventListener("keydown", (e) => {
		if (e.key !== "Escape") return;
		setMenuOpen(false);
		setSettingsOpen(false);
	});
}

/** Loads the launcher's state and wires up the window. */
async function main() {
	// each edition keeps its own worlds, backups and news
	initEditions(() => {
		if (!state) return;
		renderPresets();
		loadInstance();
		loadNews();
	});
	wireWindow();
	initLibrary({
		$,
		invoke,
		edition,
		showError,
		ago,
		when,
		duration,
		play: (invite, world) => play(invite, world),
		version: () => $("version").value,
		mistinnVersion: () => state.mistinn_version,
	});
	initWardrobe({ $, invoke, showError, accounts: () => accounts, render: (list) => renderAccounts(list) });
	state = await invoke("state");
	preset = state.recommended;
	const hw = state.hardware;
	$("hardware").textContent = `記憶體 ${gb(hw.ram_mb)} · ${hw.threads} 執行緒 · ${hw.gpu}${hw.vram_mb ? `（${gb(hw.vram_mb)}）` : ""}`;
	$("launcher-version").textContent = `v${state.launcher_version}`;
	renderPresets();
	renderAccounts(state.accounts);
	renderAdvanced();

	$("ms-login").disabled = !state.microsoft_ready;
	$("ms-note").hidden = state.microsoft_ready;
	renderOfflineGate();

	$("offline-form").addEventListener("submit", async (e) => {
		e.preventDefault();
		try {
			renderAccounts(await invoke("add_offline", { name: $("offline-name").value }));
			// the new account goes first, so the open panel would be showing somebody else's
			openWardrobe(-1);
			$("offline-name").value = "";
		} catch (err) {
			showError(String(err));
		}
	});

	const select = $("version");
	const main = document.createElement("option");
	main.value = state.mistinn_version;
	main.textContent = `${state.mistinn_version} · 霧宿：追放`;
	select.append(main);
	select.addEventListener("change", onVersionChange);
	onVersionChange();

	$("play").addEventListener("click", () => play());
	$("invite").addEventListener("input", checkInvite);
	$("join-go").addEventListener("click", () => play($("invite").value.trim()));
	$("ms-login").addEventListener("click", microsoftLogin);
	$("open-folder").addEventListener("click", () => invoke("open_instance", { version: $("version").value, edition: edition() }));
	$("open-mods").addEventListener("click", () =>
		invoke("open_mods", { version: $("version").value, edition: edition() }).catch((e) => showError(String(e))),
	);
	// the log, the advanced settings, the worlds and the screenshots sit in the same place, so one closes the others
	$("toggle-log").addEventListener("click", () => toggleSheet("log"));
	$("toggle-advanced").addEventListener("click", () => toggleSheet("advanced"));
	$("toggle-worlds").addEventListener("click", () => toggleSheet("worlds"));
	$("toggle-shots").addEventListener("click", () => toggleSheet("shots"));
	$("advanced-close").addEventListener("click", () => ($("advanced").hidden = true));
	$("worlds-close").addEventListener("click", () => ($("worlds").hidden = true));
	$("shots-close").addEventListener("click", () => ($("shots").hidden = true));
	$("export-report").addEventListener("click", exportReport);
	$("crash-export").addEventListener("click", exportReport);
	$("crash-open").addEventListener("click", () => invoke("open_crash_report").catch((e) => showError(String(e))));
	$("crash-close").addEventListener("click", () => ($("crash").hidden = true));
	$("adv-save").addEventListener("click", () => saveAdvanced(advancedFromForm()));
	$("adv-reset").addEventListener("click", () =>
		saveAdvanced({
			memory_mb: null,
			jvm_args: "",
			java_path: "",
			backups: true,
			quiet_background: true,
			quiet_prompts: true,
			auto_mods: true,
		}),
	);
	$("presets").addEventListener("click", renderAdvanced);
	$("news-toggle").addEventListener("click", () => setNewsOpen($("news-body").hidden));

	listVersions();
	checkForUpdate();
	loadNews();
	tellOfFrostsilver();

	listen("progress", ({ payload }) => {
		const pct = payload.total ? Math.round((payload.done / payload.total) * 100) : 0;
		$("bar-fill").style.width = pct + "%";
		const count = payload.stage === "loading" ? `${payload.done}%` : payload.total > 1 ? `${payload.done}/${payload.total}` : "";
		$("progress-text").textContent = `${STAGES[payload.stage] || payload.stage} ${count}`;
	});
	listen("game-log", ({ payload }) => {
		const log = $("log");
		log.textContent += payload + "\n";
		if (log.textContent.length > 200000) log.textContent = log.textContent.slice(-150000);
		log.scrollTop = log.scrollHeight;
	});
}

/**
 * Adds the other versions to the picker once the list has come. Nothing waits for it: the list is asked for over the
 * network, and until every button was tied up the one that starts the game did nothing.
 */
async function listVersions() {
	try {
		for (const v of await invoke("versions")) {
			if (v === state.mistinn_version) continue;
			const o = document.createElement("option");
			o.value = v;
			o.textContent = `${v} · 一般遊玩`;
			$("version").append(o);
		}
	} catch {
		showError("無法取得版本清單，請檢查網路。");
	}
}

/**
 * 霜銀 is no longer offered. Whoever has worlds of it left is told so, where the worlds are and how to take them over
 * to 鎏金, until they put the note away.
 */
async function tellOfFrostsilver() {
	const put = "frostsilver-closed";
	try {
		if (localStorage.getItem(put)) return;
	} catch {
		// no storage: the note simply comes again next time
	}
	const at = { version: state.mistinn_version, edition: "frostsilver" };
	const left = await invoke("worlds", at).catch(() => []);
	if (!left?.length) return;
	$("frost-convert").addEventListener("click", () => invoke("open_converter").catch((e) => showError(String(e))));
	$("frost-folder").addEventListener("click", () => invoke("open_instance", at).catch((e) => showError(String(e))));
	$("frost-close").addEventListener("click", () => {
		$("frost-note").hidden = true;
		try {
			localStorage.setItem(put, "1");
		} catch {
			// no storage: gone until the next start
		}
	});
	$("frost-note").hidden = false;
}

/**
 * Looks once, in the background, for a newer launcher; when there is one, a small mark by the version
 * opens the update window. No answer (offline, a build made outside a release) shows nothing.
 */
async function checkForUpdate() {
	const found = await invoke("update_check").catch(() => null);
	if (!found) return;
	const mark = $("update");
	mark.title = `${found.name}：點一下更新`;
	mark.hidden = false;
	mark.addEventListener("click", () => (tauri ? invoke("update_open") : window.open("update.html", "update", "width=460,height=380")));
}

/**
 * ── Stand-in for design checks in a browser ───────────────────────────
 * Sample answers for the window when it is opened in a plain browser.
 */
function mockInvoke(command) {
	const presets = [
		{ preset: "smooth", memory_mb: 4096, render_distance: 10, graphics: "fast", shaders: false },
		{ preset: "normal", memory_mb: 5376, render_distance: 14, graphics: "fancy", shaders: false },
		{ preset: "ultra", memory_mb: 6400, render_distance: 24, graphics: "fabulous", shaders: true },
	];
	const answers = {
		state: {
			hardware: { ram_mb: 16384, threads: 32, gpu: "NVIDIA GeForce RTX 5070 Ti Laptop GPU", vram_mb: 12227 },
			recommended: "ultra",
			presets,
			accounts: [
				{ name: "Hunter", kind: "offline" },
				{ name: "Signed_In", kind: "microsoft", earlier: "Hunter" },
			],
			// a design check with ?signin shows the sign-in code and its buttons
			microsoft_ready: location.search.includes("signin"),
			offline_open: true,
			mistinn_version: "26.3",
			launcher_version: "0.1.4",
			mod_version: "0.1.14",
			woodland_version: "0.1.0",
			advanced: {
				memory_mb: null,
				jvm_args: "",
				java_path: "",
				backups: true,
				quiet_background: true,
				quiet_prompts: true,
				auto_mods: true,
			},
			max_memory_mb: 14848,
		},
		instance_info: {
			played_seconds: 45300,
			last_played: Date.now() / 1000 - 7200,
			backups: [
				{ name: "1764590000.zip", time: Date.now() / 1000 - 7300, size: 48234496 },
				{ name: "1764500000.zip", time: Date.now() / 1000 - 180000, size: 47120384 },
			],
		},
		mod_news: [
			{
				version: "0.1.14",
				title: "Mistinn: Exile 0.1.14",
				published: "2026-11-30T14:17:03Z",
				notes: "## 0.1.14：航天中轉站\n\n內容強度的三種選擇照舊。\n\n### 第二張遠征地圖\n\n- 雲層上方的山頂站點，完成四份委託後開放。\n- **電纜突波**：先冒火花，再通電。\n- **空氣稀薄**：山上精力回得比較慢。\n\n### 語言\n\n- **新增日文**，與台灣中文、英式英文並列。",
				url: "https://github.com/keeiv/mistinn-exile/releases/tag/v0.1.14",
			},
			{
				version: "0.1.13",
				title: "Mistinn: Exile 0.1.13",
				published: "2026-11-29T18:15:04Z",
				notes: "## 0.1.13\n\n- 修正幾個問題。",
				url: "https://github.com/keeiv/mistinn-exile/releases/tag/v0.1.13",
			},
		],
		export_report: "reports/mistinn-report-1764590000.zip",
		worlds: [
			{
				folder: "鏽錨站",
				name: "鏽錨站",
				last_played: Date.now() / 1000 - 7200,
				seconds: 45300,
				size: 48234496,
				last: true,
				backups: [{ name: "1764590000.zip", time: Date.now() / 1000 - 7300, size: 48234496 }],
			},
			{
				folder: "New World",
				name: "New World",
				last_played: Date.now() / 1000 - 400000,
				seconds: 0,
				size: 9123456,
				last: false,
				backups: [],
			},
		],
		// the page's own pictures stand in for screenshots
		screenshots: [
			{
				name: "2026-12-04_10.11.12_鏽錨站_120_64_-35.png",
				time: Date.now() / 1000 - 600,
				place: "鏽錨站",
				at: [120, 64, -35],
				url: "assets/bg_gilded.png",
			},
			{ name: "2026-12-03_21.40.02.png", time: Date.now() / 1000 - 50000, place: "", at: null, url: "assets/bg_woodland.png" },
		],
		// a design check with ?crash shows how a crashed game is reported
		play: location.search.includes("crash")
			? {
					crashed: true,
					code: -1,
					crash_report: "crash-2026-12-01_10.00.00-client.txt",
					seconds: 42,
					tail: [
						"[Render thread/ERROR]: Unreported exception",
						"java.lang.NullPointerException: boom",
						"\tat net.minecraft.client.Minecraft.run",
					],
				}
			: { crashed: false, code: 0, crash_report: null, seconds: 1830, tail: [] },
		versions: ["26.3", "26.2", "26.1.2", "1.21.11", "1.20.1"],
		// a design check with ?update shows the mark for a newer launcher
		update_check: location.search.includes("update") ? { name: "霧宿啟動器 0.1.1（霧宿：追放 0.1.0）" } : null,
	};
	if (command === "mod_news" && arguments[1].edition === "woodland") {
		// a design check with ?offline shows 森語 without its news
		if (location.search.includes("offline")) return Promise.resolve([]);
		return Promise.resolve([
			{
				version: "0.1.0",
				title: "霧宿：森語 0.1.0",
				published: "2026-12-09T06:00:00Z",
				notes: "## 0.1.0\n\n- 八位林客、一座山谷，和一口十九年沒有響過的鐘。",
				url: "https://github.com/keeiv/mistinn-woodland/releases/tag/v0.1.0",
			},
		]);
	}
	// a design check with ?frostsilver shows the note for whoever has frostsilver worlds left
	if (command === "worlds" && arguments[1].edition === "frostsilver" && !location.search.includes("frostsilver")) {
		return Promise.resolve([]);
	}
	if (command === "save_advanced") return Promise.resolve(arguments[1].advanced);
	if (command === "microsoft_start") {
		return Promise.resolve({ user_code: "ABCD2345", verification_uri: "https://www.microsoft.com/link", interval: 5, expires_in: 900 });
	}
	if (command === "microsoft_open") return Promise.resolve();
	// the stand-in sign-in never finishes, so the code stays on show
	if (command === "microsoft_finish") return new Promise(() => {});
	if (command === "restore_backup") return Promise.resolve(answers.instance_info);
	if (command === "backup_world" || command === "restore_world") return Promise.resolve(answers.worlds);
	const mock = answers.state.accounts;
	if (command === "set_skin") {
		const bytes = new Uint8Array(arguments[1].slimArms ? arguments[1].slim : arguments[1].wide);
		mock[arguments[1].index].skin = "data:image/png;base64," + btoa(String.fromCharCode(...bytes));
		mock[arguments[1].index].slim_arms = arguments[1].slimArms;
		return Promise.resolve(mock);
	}
	if (command === "check_invite") {
		const code = arguments[1].code.toUpperCase();
		if (!code.startsWith("MIST")) return Promise.reject("這不是完整的邀請碼，請跟房主再複製一次。");
		const old = code.includes("OLD");
		return Promise.resolve({ address: "quiet-otter.jp.e4mc.link:25565", relay: true, version: old ? "0.1.0" : "0.1.1", ours: "0.1.1" });
	}
	if (command === "clear_skin") {
		mock[arguments[1].index].skin = null;
		return Promise.resolve(mock);
	}
	if (command === "list_accounts") return Promise.resolve(mock);
	if (command === "carry_on") {
		const from = arguments[1].from;
		mock[arguments[1].index].earlier = from === null ? null : mock[from].name;
		return Promise.resolve(mock);
	}
	if (command === "wardrobe" || command === "wear_skin" || command === "wear_cape") {
		const who = mock[arguments[1].index];
		who.capes ||= [
			{ id: "a", name: "Migrator", worn: true, image: mockCape("#8d2a3a", "#e8b33a") },
			{ id: "b", name: "Vanilla", worn: false, image: mockCape("#2a5a3a", "#d8d8c8") },
		];
		if (command === "wear_cape") for (const cape of who.capes) cape.worn = cape.id === arguments[1].cape;
		if (command === "wear_skin") {
			const image = arguments[1].image;
			who.skin = image ? "data:image/png;base64," + btoa(String.fromCharCode(...new Uint8Array(image))) : null;
			who.slim_arms = Boolean(image) && arguments[1].slimArms;
		}
		return Promise.resolve({ skin: who.skin || null, slim_arms: Boolean(who.slim_arms), capes: who.capes });
	}
	return Promise.resolve(answers[command]);
}

/** A cape sheet of two colours, standing in for one of the account's own. */
function mockCape(cloth, mark) {
	const canvas = document.createElement("canvas");
	canvas.width = 64;
	canvas.height = 32;
	const g = canvas.getContext("2d");
	g.fillStyle = cloth;
	g.fillRect(0, 0, 22, 17);
	g.fillStyle = mark;
	g.fillRect(4, 5, 4, 6);
	return canvas.toDataURL("image/png");
}

/**
 * Under the launcher's --selftest-window the page reports how it started; in a normal run the report is ignored.
 * Once it is up, the run asks for the update window to be opened the way the update mark opens it.
 */
function report(ok, detail) {
	invoke("selftest_report", { ok, detail })
		.then((next) => next === "update" && invoke("update_open"))
		.catch((e) => ok && invoke("selftest_report", { ok: false, detail: `update_open: ${e}` }).catch(() => {}));
}

window.addEventListener("error", (e) => report(false, `${e.message} (${e.filename}:${e.lineno})`));
window.addEventListener("unhandledrejection", (e) => report(false, String(e.reason)));
main()
	.then(() => report(true, `main page, ${accounts.length} account(s), ${$("version").options.length} version(s)`))
	.catch((e) => {
		showError(String(e));
		report(false, String(e));
	});

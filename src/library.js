/**
 * What an instance holds, in the window: its worlds (each with its own backups, and the last one played behind the
 * continue button) and its screenshots, a wall of the newest with a closer look at one.
 */

let ctx = null;
/** The worlds last read, the most recently played first. */
let worlds = [];
/** The screenshots last read, the newest first. */
let shots = [];
/** The screenshot the closer look shows, by its place in `shots`. */
let looking = -1;

/** Bytes as megabytes or kilobytes. */
function size(bytes) {
	return bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

/** What every command about the instance sends: the version and edition the window shows. */
function where() {
	return { version: ctx.version(), edition: ctx.edition() };
}

/** Whether the version the window shows is 霧宿's, whose worlds the kit records. */
function mistinn() {
	return ctx.edition() === "frostsilver" || ctx.version() === ctx.mistinnVersion();
}

// ── Worlds ────────────────────────────────────────────────────────────

/** Reads the worlds of the version shown and redraws the list and the continue button. */
export async function loadWorlds() {
	try {
		worlds = await ctx.invoke("worlds", where());
	} catch {
		worlds = [];
	}
	renderWorlds();
	renderContinue();
}

/** The continue button: the last world played, when there is one and the window is not joining a friend. */
function renderContinue() {
	const last = worlds.find((w) => w.last);
	const button = ctx.$("continue");
	button.hidden = !last;
	if (!last) return;
	ctx.$("continue-name").textContent = last.name;
	ctx.$("continue-when").textContent = ctx.ago(last.last_played);
	button.title = `直接進入「${last.name}」`;
	button.onclick = () => ctx.play(null, last.folder);
}

/** One row of the world list, with its backups folded under it. */
function worldRow(world) {
	const row = document.createElement("div");
	row.className = "world";
	const head = document.createElement("div");
	head.className = "world-head";
	const name = document.createElement("span");
	name.className = "world-name";
	name.textContent = world.name;
	const meta = document.createElement("span");
	meta.className = "note";
	const played = world.seconds ? `玩了 ${ctx.duration(world.seconds)}` : "";
	meta.textContent = [ctx.ago(world.last_played), played, size(world.size)].filter(Boolean).join(" · ");
	const go = document.createElement("button");
	go.className = "btn small";
	go.type = "button";
	go.textContent = "進入";
	go.addEventListener("click", () => ctx.play(null, world.folder));
	const more = document.createElement("button");
	more.className = "link";
	more.type = "button";
	more.textContent = world.backups.length ? `備份 ${world.backups.length}` : "備份";
	more.setAttribute("aria-expanded", "false");
	head.append(name, meta, go, more);
	const detail = document.createElement("div");
	detail.className = "world-detail";
	detail.hidden = true;
	more.addEventListener("click", () => {
		detail.hidden = !detail.hidden;
		more.setAttribute("aria-expanded", String(!detail.hidden));
	});
	const actions = document.createElement("div");
	actions.className = "row";
	const now = document.createElement("button");
	now.className = "btn small";
	now.type = "button";
	now.textContent = "現在備份這個世界";
	now.addEventListener("click", () =>
		change(
			now,
			() => ctx.invoke("backup_world", { version: ctx.version(), edition: ctx.edition(), folder: world.folder }),
			"備份中…",
			`已備份「${world.name}」。`,
		),
	);
	const open = document.createElement("button");
	open.className = "link";
	open.type = "button";
	open.textContent = "開啟資料夾";
	open.addEventListener("click", () =>
		ctx
			.invoke("open_world", { version: ctx.version(), edition: ctx.edition(), folder: world.folder })
			.catch((e) => ctx.showError(String(e))),
	);
	actions.append(now, open);
	detail.append(actions);
	for (const b of world.backups) {
		const line = document.createElement("div");
		line.className = "backup";
		const label = document.createElement("span");
		label.textContent = ctx.when(b.time);
		const bytes = document.createElement("span");
		bytes.className = "size";
		bytes.textContent = size(b.size);
		const restore = document.createElement("button");
		restore.className = "link";
		restore.type = "button";
		restore.textContent = "還原";
		// a restore replaces the world as it is now, so it takes a second click to confirm
		restore.addEventListener("click", () => {
			if (restore.dataset.armed !== "yes") {
				restore.dataset.armed = "yes";
				restore.textContent = "確定還原？現在的這個世界會先備份";
				restore.classList.add("armed");
				return;
			}
			change(
				restore,
				() => ctx.invoke("restore_world", { version: ctx.version(), edition: ctx.edition(), folder: world.folder, name: b.name }),
				"還原中…",
				`「${world.name}」已還原到 ${ctx.when(b.time)}。`,
			);
		});
		line.append(label, bytes, restore);
		detail.append(line);
	}
	row.append(head, detail);
	return row;
}

/** Runs `run`, a command that changes a world, then shows the worlds as they are afterwards. */
async function change(button, run, busy, done) {
	button.disabled = true;
	button.textContent = busy;
	try {
		ctx.showError("");
		worlds = await run();
		renderWorlds();
		renderContinue();
		ctx.$("worlds-note").textContent = done;
	} catch (e) {
		ctx.showError(String(e));
		loadWorlds();
	}
}

/** Draws the world list. */
function renderWorlds() {
	const box = ctx.$("world-list");
	box.replaceChildren();
	ctx.$("worlds-note").textContent = mistinn() ? "" : "這個版本的世界也會列在這裡，但遊玩時數只有霧宿版本會記錄。";
	if (!worlds.length) {
		const empty = document.createElement("p");
		empty.className = "note";
		empty.textContent = "這個版本還沒有世界。在遊戲裡建立一個，下次就會出現在這裡。";
		box.append(empty);
		return;
	}
	for (const world of worlds) box.append(worldRow(world));
}

// ── Screenshots ───────────────────────────────────────────────────────

/** Reads the screenshots of the version shown and draws the wall. */
export async function loadShots() {
	try {
		shots = await ctx.invoke("screenshots", where());
	} catch {
		shots = [];
	}
	const wall = ctx.$("shot-wall");
	wall.replaceChildren();
	if (!shots.length) {
		const empty = document.createElement("p");
		empty.className = "note";
		empty.textContent = "還沒有截圖。在遊戲裡按 F2，就會出現在這裡。";
		wall.append(empty);
		return;
	}
	shots.forEach((shot, i) => {
		const tile = document.createElement("button");
		tile.type = "button";
		tile.className = "shot";
		tile.title = caption(shot);
		const img = document.createElement("img");
		img.loading = "lazy";
		img.decoding = "async";
		img.alt = caption(shot);
		img.src = shot.url;
		tile.append(img);
		tile.addEventListener("click", () => look(i));
		wall.append(tile);
	});
}

/** Where and when a screenshot was taken, in words. */
function caption(shot) {
	const at = shot.at ? `X ${shot.at[0]} · Y ${shot.at[1]} · Z ${shot.at[2]}` : "";
	return [shot.place, at, ctx.when(shot.time)].filter(Boolean).join("　");
}

/** Opens the closer look at one screenshot, or closes it for -1. */
function look(index) {
	looking = index;
	const shot = shots[index];
	ctx.$("shot-view").hidden = !shot;
	if (!shot) return;
	ctx.$("shot-big").src = shot.url;
	ctx.$("shot-big").alt = caption(shot);
	ctx.$("shot-caption").textContent = caption(shot);
	ctx.$("shot-note").textContent = "";
	ctx.$("shot-prev").disabled = index <= 0;
	ctx.$("shot-next").disabled = index >= shots.length - 1;
}

/** Wires the world list, the continue button and the screenshot wall into the window. */
export function initLibrary(context) {
	ctx = context;
	ctx.$("open-shots").addEventListener("click", () => ctx.invoke("open_shots", where()).catch((e) => ctx.showError(String(e))));
	ctx.$("shot-close").addEventListener("click", () => look(-1));
	ctx.$("shot-view").addEventListener("click", (e) => {
		if (e.target === ctx.$("shot-view")) look(-1);
	});
	ctx.$("shot-prev").addEventListener("click", () => look(Math.max(0, looking - 1)));
	ctx.$("shot-next").addEventListener("click", () => look(Math.min(shots.length - 1, looking + 1)));
	ctx.$("shot-copy").addEventListener("click", async () => {
		const shot = shots[looking];
		if (!shot) return;
		ctx.$("shot-note").textContent = "複製中…";
		try {
			await ctx.invoke("copy_shot", { version: ctx.version(), edition: ctx.edition(), name: shot.name });
			ctx.$("shot-note").textContent = "已複製，可以直接貼上。";
		} catch (e) {
			ctx.$("shot-note").textContent = String(e);
		}
	});
	ctx.$("shot-reveal").addEventListener("click", () => {
		const shot = shots[looking];
		if (shot) {
			ctx.invoke("reveal_shot", { version: ctx.version(), edition: ctx.edition(), name: shot.name }).catch((e) =>
				ctx.showError(String(e)),
			);
		}
	});
	document.addEventListener("keydown", (e) => {
		if (ctx.$("shot-view").hidden) return;
		if (e.key === "Escape") look(-1);
		if (e.key === "ArrowLeft" && looking > 0) look(looking - 1);
		if (e.key === "ArrowRight" && looking < shots.length - 1) look(looking + 1);
	});
}

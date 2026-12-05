/**
 * 霧宿啟動器 update window: shows which release is out against the running one, and runs the
 * update (download, checked against its SHA-256, swapped in, restarted). Over the picture a row of
 * lamps along the pier keeps the count: one more is lit for each part that has come down, a light
 * runs along them while the new build is swapped in, and all of them flare when it is done.
 * Opened in a plain browser (design checks), a stand-in plays the whole update with sample data.
 */

const tauri = window.__TAURI__;
const invoke = tauri ? tauri.core.invoke : mockInvoke;
const listen = tauri ? tauri.event.listen : mockListen;

const $ = (id) => document.getElementById(id);
const STAGES = {
	install: "替換成新版本…",
	installer: "正在開啟安裝程式…",
	restart: "完成，正在重新啟動…",
};

/** A release and its source commit, as one short line. */
function describe(tag, commit) {
	return `${tag || "未知版本"}（${commit ? commit.slice(0, 7) : "—"}）`;
}

/** Megabytes with one decimal, for the download line. */
function mb(bytes) {
	return (bytes / 1048576).toFixed(1);
}

/** How many lamps stand along the pier. */
const LAMPS = 12;
/** How often the lamps are drawn, at most. */
const FRAME_MS = 1000 / 30;
const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
/** What the lamps show: how much has come down (0 to 1), and which part of the update is running. */
const scene = { share: 0, lit: 0, stage: "wait", since: 0, last: 0, motes: [] };

/** Moves the lamps on to a part of the update. */
function setScene(stage, share) {
	if (scene.stage !== stage) {
		scene.stage = stage;
		scene.since = performance.now();
	}
	scene.share = Math.max(0, Math.min(1, share));
}

/** Where lamp `i` stands on the canvas: along a pier that runs a little uphill to the bell. */
function lampAt(i) {
	return { x: 18 + i * 15, y: 52 - Math.round(i * 0.9) };
}

/** A spark off a lamp that has just caught. */
function spark(lamp) {
	for (let n = 0; n < 5; n++) {
		scene.motes.push({
			x: lamp.x + 0.5,
			y: lamp.y,
			vx: (Math.random() - 0.5) * 8,
			vy: -6 - Math.random() * 10,
			life: 0.9 + Math.random() * 0.6,
		});
	}
}

/** Draws the pier, its lamps and their light on the water, at most thirty times a second. */
function drawLamps(now) {
	requestAnimationFrame(drawLamps);
	if (document.hidden || now - scene.last < FRAME_MS) return;
	const dt = Math.min(0.1, (now - (scene.last || now)) / 1000);
	scene.last = now;
	const canvas = $("lamps");
	const ctx = canvas.getContext("2d");
	const t = now / 1000;
	const done = scene.stage === "done";
	const swapping = scene.stage === "install";
	// the lamps catch one at a time, never faster than a few a second, so a quick download still reads
	const wanted = done || swapping ? LAMPS : scene.stage === "wait" ? 0 : scene.share * LAMPS;
	const before = Math.floor(scene.lit);
	scene.lit = still ? wanted : Math.min(wanted, scene.lit + dt * 7);
	for (let i = before; i < Math.floor(scene.lit) && !still; i++) spark(lampAt(i));

	ctx.clearRect(0, 0, canvas.width, canvas.height);
	// the pier: planks, and a post under each lamp
	const first = lampAt(0);
	const end = lampAt(LAMPS - 1);
	ctx.fillStyle = "#2a2622";
	for (let x = first.x - 10; x <= end.x + 22; x++) {
		const y = 58 - Math.round(((x - first.x) / 15) * 0.9);
		ctx.fillRect(x, y, 1, 2);
		if ((x - first.x + 300) % 5 === 0) ctx.fillRect(x, y + 2, 1, 3 + ((x * 7) % 3));
	}
	for (let i = 0; i < LAMPS; i++) {
		const lamp = lampAt(i);
		const lit = i < Math.floor(scene.lit);
		const catching = i === Math.floor(scene.lit) && scene.lit < wanted;
		ctx.fillStyle = "#3a332b";
		ctx.fillRect(lamp.x, lamp.y + 2, 1, 5);
		ctx.fillRect(lamp.x - 1, lamp.y - 1, 3, 1);
		if (!lit && !catching) {
			// a lamp still dark; while nothing has started the first one breathes, waiting
			const waiting = i === 0 && scene.stage === "wait" && !still ? 0.35 + 0.25 * Math.sin(t * 2.2) : 0;
			ctx.fillStyle = waiting ? `rgba(232, 179, 58, ${waiting})` : "#4a4652";
			ctx.fillRect(lamp.x - 1, lamp.y, 3, 2);
			continue;
		}
		// the light that runs along the row while the new build is swapped in, and the flare when it is done
		const wave = swapping && !still ? 0.5 + 0.5 * Math.sin(t * 5 - i * 0.7) : 0;
		const flare = done && !still ? Math.max(0, 1 - (now - scene.since) / 1400) : 0;
		const flicker = still ? 1 : 0.82 + 0.12 * Math.sin(t * 7.3 + i * 2.1) + 0.06 * Math.sin(t * 13.1 + i);
		const strength = catching ? (scene.lit % 1) * 0.8 : Math.min(1.6, flicker + wave * 0.5 + flare * 0.7);
		const r = 7 + wave * 3 + flare * 6;
		ctx.globalCompositeOperation = "lighter";
		const halo = ctx.createRadialGradient(lamp.x + 0.5, lamp.y + 1, 0, lamp.x + 0.5, lamp.y + 1, r);
		halo.addColorStop(0, `rgba(255, 196, 122, ${0.5 * strength})`);
		halo.addColorStop(0.45, `rgba(232, 161, 94, ${0.18 * strength})`);
		halo.addColorStop(1, "rgba(232, 161, 94, 0)");
		ctx.fillStyle = halo;
		ctx.fillRect(lamp.x - r, lamp.y - r, r * 2 + 1, r * 2 + 2);
		// its light on the water under the pier, broken by the swell
		for (let k = 0; k < 7; k++) {
			const shift = still ? 0 : Math.round(Math.sin(t * 2.4 + k * 1.3 + i) * 1.2);
			ctx.fillStyle = `rgba(255, 196, 122, ${(0.3 - k * 0.035) * strength})`;
			ctx.fillRect(lamp.x + shift - (k % 2), 63 + k * 2 - Math.round(i * 0.5), 2 + (k % 2), 1);
		}
		ctx.globalCompositeOperation = "source-over";
		ctx.fillStyle = "#b9743c";
		ctx.fillRect(lamp.x - 1, lamp.y, 3, 2);
		ctx.fillStyle = strength > 0.6 ? "#ffe9b8" : "#ffd08a";
		ctx.fillRect(lamp.x, lamp.y, 1, 1 + (strength > 0.6 ? 1 : 0));
	}
	// sparks off the lamps that have just caught
	scene.motes = scene.motes.filter((m) => (m.life -= dt) > 0);
	for (const m of scene.motes) {
		m.x += m.vx * dt;
		m.y += m.vy * dt;
		m.vy += 9 * dt;
		ctx.fillStyle = `rgba(255, 220, 150, ${Math.min(1, m.life)})`;
		ctx.fillRect(Math.round(m.x), Math.round(m.y), 1, 1);
	}
	// every lamp lit: a ring goes out from the bell over the water
	if (done && !still) {
		const phase = ((now - scene.since) % 1600) / 1600;
		ctx.strokeStyle = `rgba(240, 220, 140, ${0.5 * (1 - phase)})`;
		ctx.lineWidth = 1;
		ctx.beginPath();
		ctx.ellipse(end.x + 18, end.y + 6, 6 + phase * 70, 3 + phase * 20, 0, 0, Math.PI * 2);
		ctx.stroke();
	}
}

/** Shows a step of the update, moving the bar and the lamps along with it. */
function showProgress({ stage, done, total }) {
	$("progress").hidden = false;
	if (stage === "download") {
		const pct = total ? Math.min(100, Math.round((done / total) * 100)) : 0;
		setScene("download", total ? done / total : 0);
		$("fill").style.width = pct + "%";
		$("status").textContent = `下載中 ${mb(done)} / ${mb(total)} MB，下載後核對 SHA-256`;
		return;
	}
	$("fill").style.width = "100%";
	$("status").textContent = STAGES[stage] || stage;
	setScene(stage === "restart" || stage === "installer" ? "done" : "install", 1);
	if (stage === "restart" || stage === "installer") {
		document.body.classList.remove("working");
		document.body.classList.add("done");
		$("title").textContent = "更新完成";
	}
}

/** Shows what went wrong and lets the player try again or close the window. */
function showError(message) {
	document.body.classList.remove("working");
	// the lamps stay as far as they got, and stop where they are
	setScene("stopped", scene.share);
	$("error").hidden = false;
	$("error").textContent = `更新失敗：${message}`;
	$("start").textContent = "再試一次";
	$("actions").hidden = false;
}

/** Runs the update; the window closes with the launcher once the new one starts. */
async function start() {
	$("error").hidden = true;
	$("actions").hidden = true;
	document.body.classList.add("working");
	showProgress({ stage: "download", done: 0, total: 0 });
	try {
		await invoke("update_apply");
	} catch (err) {
		showError(String(err));
	}
}

/** Closes this window and leaves the launcher as it is. */
function later() {
	if (tauri) {
		tauri.window.getCurrentWindow().close();
	} else {
		window.close();
	}
}

/** Fills the window with the release that is out, or says there is nothing to do. */
async function main() {
	const found = await invoke("update_info");
	if (!found) {
		$("title").textContent = "已是最新版本";
		$("start").hidden = true;
		$("later").textContent = "關閉";
	} else {
		$("name").textContent = found.name;
		$("current").textContent = describe(found.current_tag, found.current_commit);
		$("latest").textContent = describe(found.tag, found.commit);
	}
	$("start").addEventListener("click", start);
	$("later").addEventListener("click", later);
	requestAnimationFrame(drawLamps);
	listen("update-progress", ({ payload }) => showProgress(payload));
}

/** Sample answers for a design check in a plain browser. */
function mockInvoke(command) {
	if (command === "update_info") {
		return Promise.resolve({
			tag: "v0.1.1-mod.0.1.0",
			name: "霧宿啟動器 0.1.1（霧宿：追放 0.1.0）",
			commit: "3c03fe0e1a9c4a8b2f7d6e5c4b3a29180f7e6d5c",
			current_tag: "v0.1.0-mod.0.1.0",
			current_commit: "a457322676f1fb8d370b7c24fb554db1184f7016",
		});
	}
	if (command === "update_apply") {
		const total = 27301888;
		const steps = [
			...Array.from({ length: 12 }, (_, i) => ({ stage: "download", done: (total * (i + 1)) / 12, total })),
			{ stage: "install" },
		];
		steps.push({ stage: "restart" });
		steps.forEach((step, i) => setTimeout(() => mockHandlers.forEach((h) => h({ payload: step })), 400 * (i + 1)));
		return new Promise(() => {});
	}
	return Promise.resolve(null);
}

const mockHandlers = [];

/** Stand-in for Tauri's event listener in a plain browser. */
function mockListen(_event, handler) {
	mockHandlers.push(handler);
	return Promise.resolve();
}

/** Under the launcher's --selftest-window this window reports how it started; in a normal run the report is ignored. */
function report(ok, detail) {
	if (tauri) invoke("selftest_report", { ok, detail }).catch(() => {});
}

window.addEventListener("error", (e) => report(false, `${e.message} (${e.filename}:${e.lineno})`));
window.addEventListener("unhandledrejection", (e) => report(false, String(e.reason)));
main()
	.then(() => report(true, `update window, ${$("title").textContent}`))
	.catch((e) => report(false, String(e)));

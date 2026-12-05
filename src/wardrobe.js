/**
 * What an account wears, in the window: the player drawn from their skin, to turn round, and the ways to change it.
 *
 * An offline account's skin is the launcher's own: the game picks an offline player's default skin, and with it wide
 * or slim arms, from the account's id, so the launcher keeps both versions of the player's skin, the arms widened or
 * narrowed from the one they drew; old 64x32 skins are brought up to 64x64 first.
 *
 * A signed-in account's skin and cape are the Minecraft account's own: changing them here changes them everywhere.
 * Such an account can also carry on from an offline one, so the worlds that knew the player before still do.
 */

import { turnable } from "./figure.js";

let ctx = null;
/** The account whose panel is open, by its place in the list, or -1. */
let open = -1;
/** What the signed-in account in the panel wears and owns, as last read; null for an offline account. */
let worn = null;
/** Draws a new outfit on the figure. */
let show = null;

/** The account whose panel is open, or -1. */
export function wardrobeFor() {
	return open;
}

/** A PNG data URL as an image, or null when there is none or it cannot be read. */
function picture(dataUrl) {
	if (!dataUrl) return Promise.resolve(null);
	return new Promise((resolve) => {
		const img = new Image();
		img.onload = () => resolve(img);
		img.onerror = () => resolve(null);
		img.src = dataUrl;
	});
}

/** Reads an image file the player picked into an Image element. */
function loadImage(file) {
	return new Promise((resolve, reject) => {
		const fail = () => reject(new Error("無法讀取這張圖片。"));
		const img = new Image();
		img.onload = () => resolve(img);
		img.onerror = fail;
		// the launcher window's image policy allows data: URLs
		const reader = new FileReader();
		reader.onload = () => {
			img.src = reader.result;
		};
		reader.onerror = fail;
		reader.readAsDataURL(file);
	});
}

/** The skin as 64x64 pixels: an old 64x32 skin gets its left arm and leg from the right ones. */
function toModern(img) {
	if (img.width !== 64 || (img.height !== 64 && img.height !== 32)) {
		throw new Error("皮膚必須是 64×64 或 64×32 的 PNG。");
	}
	const canvas = document.createElement("canvas");
	canvas.width = 64;
	canvas.height = 64;
	const g = canvas.getContext("2d");
	g.drawImage(img, 0, 0);
	if (img.height === 32) {
		g.drawImage(img, 0, 16, 16, 16, 16, 48, 16, 16);
		g.drawImage(img, 40, 16, 16, 16, 32, 48, 16, 16);
	}
	return canvas;
}

/** Where each arm's faces are, for both layers: [x, y] of the 16x16 block each lives in. */
const ARMS = [
	[40, 16],
	[40, 32],
	[32, 48],
	[48, 48],
];

/**
 * Converts the arms of a skin between wide (4 pixels) and slim (3 pixels): each face is copied
 * column by column, a column repeated to widen it or dropped to narrow it.
 */
function convertArms(source, toSlim) {
	const canvas = document.createElement("canvas");
	canvas.width = 64;
	canvas.height = 64;
	const g = canvas.getContext("2d");
	g.drawImage(source, 0, 0);
	for (const [bx, by] of ARMS) {
		g.clearRect(bx, by, 16, 16);
		// [x in the wide layout, x in the slim layout, top row, height, width wide, width slim]
		const faces = [
			[4, 4, 0, 4, 4, 3], // top
			[8, 7, 0, 4, 4, 3], // bottom
			[0, 0, 4, 12, 4, 4], // outer side
			[4, 4, 4, 12, 4, 3], // front
			[8, 7, 4, 12, 4, 4], // inner side
			[12, 11, 4, 12, 4, 3], // back
		];
		for (const [wx, sx, top, height, ww, sw] of faces) {
			const [fromX, toX, fromW, toW] = toSlim ? [wx, sx, ww, sw] : [sx, wx, sw, ww];
			for (let c = 0; c < toW; c++) {
				// spread the columns: the last one repeats when widening, the third goes when narrowing
				const src = Math.min(fromW - 1, toW > fromW && c === toW - 1 ? fromW - 1 : toW < fromW && c >= 2 ? c + 1 : c);
				g.drawImage(source, bx + fromX + src, by + top, 1, height, bx + toX + c, by + top, 1, height);
			}
		}
	}
	return canvas;
}

/** A canvas as PNG bytes, the way the Rust side takes them. */
function pngBytes(canvas) {
	const data = atob(canvas.toDataURL("image/png").split(",")[1]);
	return Array.from(data, (c) => c.charCodeAt(0));
}

/** What the panel's account wears now: its skin, the width of its arms and, signed in, its capes. */
function look() {
	const a = ctx.accounts()[open];
	return worn || { skin: a ? a.skin : null, slim_arms: Boolean(a && a.slim_arms), capes: [] };
}

/** Draws the figure and sets the controls from what the account wears. */
async function dress() {
	const at = open;
	const now = look();
	const cape = now.capes.find((c) => c.worn);
	const [skin, back] = await Promise.all([picture(now.skin), picture(cape ? cape.image : null)]);
	if (open !== at) return;
	document.querySelector(`input[name="arms"][value="${now.slim_arms ? "slim" : "wide"}"]`).checked = true;
	ctx.$("skin-clear").disabled = !now.skin;
	show(skin, back, now.slim_arms);
	renderCapes(now.capes);
}

/** The capes the account owns, the one worn marked, and wearing none first. */
function renderCapes(capes) {
	const box = ctx.$("capes");
	box.replaceChildren();
	ctx.$("cape-none").hidden = capes.length > 0 || !worn;
	if (!capes.length) return;
	const choices = [{ id: null, name: "不穿", worn: !capes.some((c) => c.worn) }, ...capes];
	for (const cape of choices) {
		const button = document.createElement("button");
		button.type = "button";
		button.className = "cape";
		button.setAttribute("role", "radio");
		button.setAttribute("aria-checked", String(cape.worn));
		button.textContent = cape.name;
		button.addEventListener("click", () => change(() => ctx.invoke("wear_cape", { index: open, cape: cape.id })));
		box.append(button);
	}
}

/** The offline accounts a signed-in one can carry on from, the one it does chosen. */
function renderCarryOn(a) {
	const select = ctx.$("carry-on");
	select.replaceChildren(new Option("不沿用", ""));
	let found = false;
	ctx.accounts().forEach((other, i) => {
		if (other.kind !== "offline") return;
		const chosen = !found && other.name === a.earlier;
		found = found || chosen;
		select.add(new Option(other.name, String(i), false, chosen));
	});
	// the account it carries on from may have been removed from the list since; the link stays until it is changed
	if (a.earlier && !found) select.add(new Option(`${a.earlier}（已不在清單）`, "kept", false, true));
}

/**
 * Changes what the signed-in account wears: `ask` does it and answers with the wardrobe as it then is. The faces in
 * the account list follow.
 */
async function change(ask) {
	const at = open;
	try {
		ctx.showError("");
		ctx.$("skin-panel").classList.add("busy");
		const next = await ask();
		const list = await ctx.invoke("list_accounts");
		ctx.render(list);
		if (open !== at) return;
		worn = next;
		await dress();
	} catch (err) {
		ctx.showError(err.message || String(err));
		if (open === at) await dress();
	} finally {
		ctx.$("skin-panel").classList.remove("busy");
	}
}

/** Saves an offline account's skin in both arm widths. */
async function saveOffline(canvas, slimArms) {
	const wide = slimArms ? convertArms(canvas, false) : canvas;
	const slim = slimArms ? canvas : convertArms(canvas, true);
	const keep = open;
	ctx.render(await ctx.invoke("set_skin", { index: open, wide: pngBytes(wide), slim: pngBytes(slim), slimArms }));
	if (open === keep) await dress();
}

/** Puts a skin on the panel's account, whichever kind it is. */
function wear(canvas, slimArms) {
	if (!worn) return saveOffline(canvas, slimArms);
	return change(() => ctx.invoke("wear_skin", { index: open, image: pngBytes(canvas), slimArms }));
}

/** Opens the panel for an account, or closes it when there is none. */
export async function openWardrobe(index) {
	open = index;
	const a = ctx.accounts()[index];
	ctx.$("skin-panel").hidden = !a;
	if (!a) return;
	const signedIn = a.kind === "microsoft";
	worn = signedIn ? { skin: a.skin, slim_arms: Boolean(a.slim_arms), capes: [] } : null;
	ctx.$("skin-title").textContent = signedIn ? `${a.name} 的皮膚與披風` : `${a.name} 的離線皮膚`;
	ctx.$("skin-note").textContent = signedIn
		? "64×64 或 64×32 的 PNG。這裡的更換會直接改到你的 Minecraft 帳號，在哪裡遊玩都看得到。"
		: "64×64 或 64×32 的 PNG。離線遊玩時套用，所有版本都適用。";
	ctx.$("cape-block").hidden = !signedIn;
	ctx.$("carry-block").hidden = !signedIn;
	ctx.$("cape-none").hidden = true;
	if (signedIn) renderCarryOn(a);
	await dress();
	if (!signedIn) return;
	try {
		const read = await ctx.invoke("wardrobe", { index });
		if (open !== index) return;
		worn = read;
		ctx.render(await ctx.invoke("list_accounts"));
		if (open === index) await dress();
	} catch (err) {
		if (open === index) ctx.$("skin-note").textContent = `現在讀不到這個帳號的皮膚與披風：${err.message || String(err)}`;
	}
}

/** Wires the panel. `context` gives the page's own helpers: invoke, $, showError, accounts() and render(list). */
export function initWardrobe(context) {
	ctx = context;
	const $ = ctx.$;
	show = turnable($("skin-figure"));
	$("skin-pick").addEventListener("click", () => $("skin-file").click());
	$("skin-file").addEventListener("change", async () => {
		const file = $("skin-file").files[0];
		$("skin-file").value = "";
		if (!file) return;
		try {
			ctx.showError("");
			const slimArms = document.querySelector('input[name="arms"]:checked').value === "slim";
			await wear(toModern(await loadImage(file)), slimArms);
		} catch (err) {
			ctx.showError(err.message || String(err));
		}
	});
	for (const radio of document.querySelectorAll('input[name="arms"]')) {
		// the same picture, now drawn for the other arms
		radio.addEventListener("change", async () => {
			try {
				const now = look();
				const img = await picture(now.skin);
				if (!img) {
					// the default skin's arms are not the player's to choose
					await dress();
					return;
				}
				const slim = radio.value === "slim";
				const skin = toModern(img);
				await wear(worn && slim !== now.slim_arms ? convertArms(skin, slim) : skin, slim);
			} catch (err) {
				ctx.showError(err.message || String(err));
			}
		});
	}
	$("skin-clear").addEventListener("click", async () => {
		if (worn) {
			await change(() => ctx.invoke("wear_skin", { index: open, image: null, slimArms: false }));
			return;
		}
		const keep = open;
		ctx.render(await ctx.invoke("clear_skin", { index: open }));
		if (open === keep) await dress();
	});
	$("carry-on").addEventListener("change", async () => {
		const value = $("carry-on").value;
		if (value === "kept") return;
		try {
			ctx.showError("");
			const list = await ctx.invoke("carry_on", { index: open, from: value === "" ? null : Number(value) });
			ctx.render(list);
			if (list[open]) renderCarryOn(list[open]);
		} catch (err) {
			ctx.showError(err.message || String(err));
		}
	});
}

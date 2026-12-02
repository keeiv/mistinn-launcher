/**
 * The two editions of 霧宿 on the rail: 鎏金 (gilded, the Fabric build) and 霜銀 (frostsilver, the
 * NeoForge build). Choosing one sets body[data-edition], which changes the picture, the accent and
 * which controls show, and is remembered in this browser. Over the picture, its lights glow and
 * flicker, the bell tolls a slow ring now and then, and the air moves: warm motes rising off the
 * gilded shore, snow falling on the frostsilver one. Everything is drawn one picture pixel at a time,
 * so it stays as blocky as the painting under it.
 */

/** The pictures' own size: what lights.json measures in. */
const ART_W = 480;
const ART_H = 270;
/** How often the air is drawn, at most. */
const FRAME_MS = 1000 / 30;

const EDITIONS = {
	gilded: {
		name: "鎏金",
		tagline: "鏽錨站特派追獵者 · 世界邊緣禁區",
		motes: { count: 70, colours: ["#f0dc8c", "#e8b33a", "#c8743a"], rise: true },
		ring: "232, 179, 58",
	},
	frostsilver: {
		name: "霜銀",
		tagline: "霜落的海岸 · 鐘聲凍在霧裡",
		motes: { count: 110, colours: ["#ffffff", "#dceaf4", "#b9d3e6"], rise: false },
		ring: "220, 234, 244",
	},
};

let current = "gilded";
let lights = { gilded: [], frostsilver: [] };
let motes = [];
let canvas = null;
let ctx = null;
let scale = 1;
let offsetX = 0;
let offsetY = 0;
let last = 0;
const started = performance.now();
const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** The edition chosen now. */
export function edition() {
	return current;
}

/** Whether the chosen edition can be played from here yet: the frostsilver one has no release to install. */
export function playable() {
	return current !== "frostsilver";
}

/** Sets up the rail and the moving air; `changed` runs whenever the edition is switched. */
export async function initEditions(changed) {
	canvas = document.getElementById("ambience");
	ctx = canvas.getContext("2d");
	for (const button of document.querySelectorAll(".game")) {
		button.addEventListener("click", () => choose(button.dataset.edition, changed));
	}
	choose(EDITIONS[remembered()] ? remembered() : "gilded", changed);
	try {
		const found = await fetch("assets/lights.json").then((r) => r.json());
		lights = { gilded: found.gilded || [], frostsilver: found.frostsilver || [] };
	} catch {
		// no lights to make glow: the air still moves
	}
	window.addEventListener("resize", fit);
	fit();
	requestAnimationFrame(frame);
}

/** The edition chosen last time, or null when this browser keeps nothing. */
function remembered() {
	try {
		return localStorage.getItem("edition");
	} catch {
		return null;
	}
}

/** Switches to an edition: the page, the rail and the air follow, and the choice is kept. */
function choose(name, changed) {
	current = name;
	document.body.dataset.edition = name;
	for (const button of document.querySelectorAll(".game")) {
		button.setAttribute("aria-pressed", String(button.dataset.edition === name));
	}
	document.getElementById("edition-name").textContent = EDITIONS[name].name;
	document.getElementById("edition-tagline").textContent = EDITIONS[name].tagline;
	document.getElementById("frost-note").hidden = name !== "frostsilver";
	try {
		localStorage.setItem("edition", name);
	} catch {
		// a browser that keeps nothing: the choice lasts until it closes
	}
	seed();
	if (changed) changed(name);
}

/** One canvas pixel to one picture pixel, laid over the picture as the page covers the window with it. */
function fit() {
	const box = canvas.parentElement.getBoundingClientRect();
	scale = Math.max(box.width / ART_W, box.height / ART_H);
	canvas.width = Math.ceil(box.width / scale);
	canvas.height = Math.ceil(box.height / scale);
	offsetX = (box.width / scale - ART_W) / 2;
	offsetY = (box.height / scale - ART_H) / 2;
	seed();
}

/** A fresh sky of motes or snow for the edition shown, spread all over. */
function seed() {
	if (!canvas) return;
	const spec = EDITIONS[current].motes;
	motes = Array.from({ length: spec.count }, () => mote(spec, true));
}

/** One mote or flake: anywhere in the sky, or coming in at its edge. */
function mote(spec, anywhere) {
	const w = canvas.width || ART_W;
	const h = canvas.height || ART_H;
	return {
		x: Math.random() * w,
		y: anywhere ? Math.random() * h : spec.rise ? h + 2 : -2,
		speed: spec.rise ? 3 + Math.random() * 6 : 6 + Math.random() * 12,
		sway: Math.random() * Math.PI * 2,
		size: Math.random() < 0.18 ? 2 : 1,
		colour: spec.colours[Math.floor(Math.random() * spec.colours.length)],
		blink: Math.random() * Math.PI * 2,
	};
}

/** Draws the lights, the bell's ring and the air, at most thirty times a second, and not while hidden. */
function frame(now) {
	requestAnimationFrame(frame);
	if (document.hidden || now - last < FRAME_MS) return;
	const dt = Math.min(0.1, (now - (last || now)) / 1000);
	last = now;
	const t = (now - started) / 1000;
	ctx.clearRect(0, 0, canvas.width, canvas.height);
	glow(t);
	ring(t);
	if (!still) air(dt, t);
}

/** Each light in the picture: a soft halo that breathes, lamps flickering, the bell slower and steadier. */
function glow(t) {
	ctx.globalCompositeOperation = "lighter";
	for (const [i, light] of (lights[current] || []).entries()) {
		const x = light.x + offsetX;
		const y = light.y + offsetY;
		const flame = light.kind === "lamp" || light.kind === "window";
		const wave = flame ? 0.75 + 0.15 * Math.sin(t * 7.3 + i * 2.1) + 0.1 * Math.sin(t * 13.1 + i) : 0.8 + 0.2 * Math.sin(t * 1.3 + i);
		const strength = still ? 0.8 : wave;
		const r = Math.max(2, light.r * (0.9 + 0.1 * strength));
		const halo = ctx.createRadialGradient(x, y, 0, x, y, r);
		halo.addColorStop(0, hexA(light.color, 0.42 * strength));
		halo.addColorStop(0.45, hexA(light.color, 0.16 * strength));
		halo.addColorStop(1, hexA(light.color, 0));
		ctx.fillStyle = halo;
		ctx.fillRect(x - r, y - r, r * 2, r * 2);
		if (light.kind === "lighthouse" && !still) {
			// the lamp turns: a beam sweeping across the fog
			const angle = t * 0.6 + i;
			const reach = 120;
			ctx.save();
			ctx.translate(x, y);
			ctx.rotate(Math.sin(angle) * 0.9);
			const beam = ctx.createLinearGradient(0, 0, reach, 0);
			beam.addColorStop(0, hexA(light.color, 0.22 * Math.max(0, Math.cos(angle))));
			beam.addColorStop(1, hexA(light.color, 0));
			ctx.fillStyle = beam;
			ctx.beginPath();
			ctx.moveTo(0, 0);
			ctx.lineTo(reach, -9);
			ctx.lineTo(reach, 9);
			ctx.closePath();
			ctx.fill();
			ctx.restore();
		}
	}
	ctx.globalCompositeOperation = "source-over";
}

/** Now and then the bell tolls: a faint ring goes out from it over the water. */
function ring(t) {
	if (still) return;
	const bell = (lights[current] || []).find((l) => l.kind === "bell");
	if (!bell) return;
	const period = 9;
	const phase = (t % period) / 3;
	if (phase > 1) return;
	const x = bell.x + offsetX;
	const y = bell.y + offsetY;
	ctx.strokeStyle = `rgba(${EDITIONS[current].ring}, ${0.45 * (1 - phase)})`;
	ctx.lineWidth = 1;
	ctx.beginPath();
	ctx.ellipse(x, y, 4 + phase * 46, 2 + phase * 14, 0, 0, Math.PI * 2);
	ctx.stroke();
}

/** Motes rising off the gilded shore, or snow coming down on the frostsilver one, each a pixel or two. */
function air(dt, t) {
	const spec = EDITIONS[current].motes;
	for (let i = 0; i < motes.length; i++) {
		const m = motes[i];
		m.sway += dt * 1.4;
		if (spec.rise) {
			m.y -= m.speed * dt;
			m.x += Math.sin(m.sway) * 4 * dt;
		} else {
			m.y += m.speed * dt;
			m.x += (Math.sin(m.sway) * 3 - 4) * dt;
		}
		if (m.y < -3 || m.y > canvas.height + 3 || m.x < -3 || m.x > canvas.width + 3) {
			motes[i] = mote(spec, false);
			motes[i].x = spec.rise ? Math.random() * canvas.width : Math.random() * (canvas.width + 40);
			continue;
		}
		const alpha = spec.rise ? 0.35 + 0.45 * Math.abs(Math.sin(t * 2 + m.blink)) : 0.55 + 0.35 * Math.abs(Math.sin(t * 0.8 + m.blink));
		ctx.fillStyle = hexA(m.colour, alpha);
		ctx.fillRect(Math.round(m.x), Math.round(m.y), m.size, m.size);
	}
}

/** A #rrggbb colour at an opacity, for the canvas. */
function hexA(hex, alpha) {
	const n = parseInt(hex.slice(1), 16);
	return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${Math.max(0, Math.min(1, alpha))})`;
}

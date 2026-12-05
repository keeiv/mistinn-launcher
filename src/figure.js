/**
 * A player drawn from their skin, to turn round with the mouse: the six parts of the game's player and the layer over
 * each, a cape behind when there is one. Drawn straight onto a canvas, each face of each box a slanted copy of its
 * piece of the skin; there is no perspective, the way the game's own inventory shows a player.
 */

/** A box's six faces: its normal, the corner its picture starts at, and where the picture's two edges run. */
function faces(w, h, d, u, v) {
	// each corner is [x, y, z] in units of the box, 0 or 1 a side; the picture's top edge runs along `across`
	return [
		{ normal: [0, 0, 1], from: [0, 1, 1], across: [1, 0, 0], down: [0, -1, 0], rect: [u + d, v + d, w, h] },
		{ normal: [0, 0, -1], from: [1, 1, 0], across: [-1, 0, 0], down: [0, -1, 0], rect: [u + 2 * d + w, v + d, w, h] },
		{ normal: [-1, 0, 0], from: [0, 1, 0], across: [0, 0, 1], down: [0, -1, 0], rect: [u, v + d, d, h] },
		{ normal: [1, 0, 0], from: [1, 1, 1], across: [0, 0, -1], down: [0, -1, 0], rect: [u + d + w, v + d, d, h] },
		{ normal: [0, 1, 0], from: [0, 1, 0], across: [1, 0, 0], down: [0, 0, 1], rect: [u + d, v, w, d] },
		{ normal: [0, -1, 0], from: [0, 0, 0], across: [1, 0, 0], down: [0, 0, 1], rect: [u + d + w, v, w, d] },
	];
}

/**
 * The parts of a player, the front facing +z and the feet on y = 0: where each box is, where its picture and its
 * layer's picture sit on the skin.
 */
function parts(slim) {
	const arm = slim ? 3 : 4;
	return [
		{ min: [-4, 24, -4], size: [8, 8, 8], skin: [0, 0], layer: [32, 0] },
		{ min: [-4, 12, -2], size: [8, 12, 4], skin: [16, 16], layer: [16, 32] },
		{ min: [-4 - arm, 12, -2], size: [arm, 12, 4], skin: [40, 16], layer: [40, 32] },
		{ min: [4, 12, -2], size: [arm, 12, 4], skin: [32, 48], layer: [48, 48] },
		{ min: [-4, 0, -2], size: [4, 12, 4], skin: [0, 16], layer: [0, 32] },
		{ min: [0, 0, -2], size: [4, 12, 4], skin: [16, 48], layer: [0, 48] },
	];
}

/** How far a cape hangs away from the back, in radians. */
const CAPE_TILT = 0.14;

/** Whether box `a` cannot hide any of box `b` from where the viewer stands: a flat gap lies between them, `b` on the viewer's side. */
function behind(a, b, toViewer) {
	for (let i = 0; i < 3; i++) {
		if (Math.abs(toViewer[i]) < 1e-6) continue;
		if (a.min[i] + a.size[i] <= b.min[i]) return toViewer[i] > 0;
		if (b.min[i] + b.size[i] <= a.min[i]) return toViewer[i] < 0;
	}
	return false;
}

/** The boxes from the farthest to the nearest. */
function farthestFirst(boxes, toViewer) {
	const left = boxes.slice();
	const order = [];
	while (left.length) {
		// the next one is a box that none of the others stands behind
		let pick = left.findIndex((a) => left.every((b) => a === b || !behind(b, a, toViewer)));
		if (pick < 0) pick = 0;
		order.push(left.splice(pick, 1)[0]);
	}
	return order;
}

/**
 * Draws the player into `canvas`. `skin` and `cape` are images or canvases (a cape may be null), `slim` is the width
 * of the arms, `yaw` and `pitch` turn the player, in radians.
 */
export function drawFigure(canvas, skin, cape, slim, yaw, pitch) {
	const g = canvas.getContext("2d");
	g.setTransform(1, 0, 0, 1, 0, 0);
	g.clearRect(0, 0, canvas.width, canvas.height);
	g.imageSmoothingEnabled = false;
	const scale = Math.min(canvas.width / 24, canvas.height / 37);
	const [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
	// turned round the upright line first, then tipped towards the viewer; the eye looks along -z
	const turn = ([x, y, z]) => {
		const [tx, tz] = [x * cy + z * sy, -x * sy + z * cy];
		return [tx, y * cp - tz * sp, y * sp + tz * cp];
	};
	const place = (p) => {
		const [x, y] = turn([p[0], p[1] - 16, p[2]]);
		return [canvas.width / 2 + x * scale, canvas.height / 2 - y * scale];
	};
	// the way to the viewer, as the player's own directions
	const toViewer = [-sy * cp, sp, cy * cp];
	const facing = (normal) => normal[0] * toViewer[0] + normal[1] * toViewer[1] + normal[2] * toViewer[2];

	/** One face: `corner` gives the place of a point of the box from its 0-or-1 coordinates. */
	const paint = (image, face, corner, shade) => {
		const [sx, sy0, sw, sh] = face.rect;
		const from = corner(face.from);
		const across = corner(face.from.map((c, i) => c + face.across[i]));
		const down = corner(face.from.map((c, i) => c + face.down[i]));
		g.setTransform(
			(across[0] - from[0]) / sw,
			(across[1] - from[1]) / sw,
			(down[0] - from[0]) / sh,
			(down[1] - from[1]) / sh,
			from[0],
			from[1],
		);
		g.drawImage(image, sx, sy0, sw, sh, 0, 0, sw, sh);
		if (shade > 0) {
			g.fillStyle = `rgba(0, 0, 0, ${shade})`;
			g.fillRect(0, 0, sw, sh);
		}
	};
	/** How much darker a face is than the one the light falls on: the top is lit, the underside is not. */
	const dim = (normal) => (normal[1] > 0 ? 0 : normal[1] < 0 ? 0.35 : normal[0] === 0 ? 0.08 : 0.2);

	const boxes = parts(slim).map((part) => ({ ...part, cape: false }));
	if (cape) boxes.push({ min: [-5, 8, -6], size: [10, 16, 4], cape: true });
	for (const box of farthestFirst(boxes, toViewer)) {
		if (box.cape) {
			// the cape's own box faces backwards and hangs from the shoulders, swung a little away from the legs
			const [ct, st] = [Math.cos(CAPE_TILT), Math.sin(CAPE_TILT)];
			const corner = ([x, y, z]) => {
				const [lx, ly, lz] = [-(x * 10 - 5), y * 16 - 16, -z];
				return place([lx, 24 + ly * ct - lz * st, -2 + ly * st + lz * ct]);
			};
			const back = (n) => [-n[0], n[1] * ct + n[2] * st, n[1] * st - n[2] * ct];
			for (const face of faces(10, 16, 1, 0, 0)) {
				if (facing(back(face.normal)) > 0) paint(cape, face, corner, dim(face.normal));
			}
			continue;
		}
		const [w, h, d] = box.size;
		const inner = (c) => place(c.map((v, i) => box.min[i] + v * box.size[i]));
		// the layer stands half a pixel off the part all round
		const outer = (c) => place(c.map((v, i) => box.min[i] - 0.5 + v * (box.size[i] + 1)));
		const layer = faces(w, h, d, box.layer[0], box.layer[1]);
		// the far side of the layer shows through its gaps, so it goes first; then the part, then the near side
		for (const face of layer) if (facing(face.normal) < 0) paint(skin, face, outer, 0);
		for (const face of faces(w, h, d, box.skin[0], box.skin[1])) {
			if (facing(face.normal) > 0) paint(skin, face, inner, dim(face.normal));
		}
		for (const face of layer) if (facing(face.normal) > 0) paint(skin, face, outer, 0);
	}
	g.setTransform(1, 0, 0, 1, 0, 0);
}

/** A plain skin for a player who has none: the launcher's default face on a figure of one colour. */
export function plainSkin() {
	const canvas = document.createElement("canvas");
	canvas.width = 64;
	canvas.height = 64;
	const g = canvas.getContext("2d");
	g.fillStyle = "#6b5b3a";
	// the head, then the body with the right arm and leg, then the left arm and leg; the layers stay empty
	g.fillRect(0, 0, 32, 16);
	g.fillRect(0, 16, 56, 16);
	g.fillRect(16, 48, 32, 16);
	g.fillStyle = "#2a2219";
	g.fillRect(10, 11, 1, 1);
	g.fillRect(13, 11, 1, 1);
	return canvas;
}

/**
 * Makes `canvas` a figure the player turns by dragging, or with the arrow keys when it has the focus. Returns
 * `show(skin, cape, slim)`, which draws a new outfit at the angle the figure was left at.
 */
export function turnable(canvas) {
	let [yaw, pitch] = [-0.5, 0.15];
	let worn = { skin: plainSkin(), cape: null, slim: false };
	const draw = () => drawFigure(canvas, worn.skin, worn.cape, worn.slim, yaw, pitch);
	const turnBy = (dx, dy) => {
		yaw += dx;
		pitch = Math.max(-0.6, Math.min(0.6, pitch + dy));
		draw();
	};
	let last = null;
	canvas.addEventListener("pointerdown", (e) => {
		last = [e.clientX, e.clientY];
		canvas.setPointerCapture(e.pointerId);
	});
	canvas.addEventListener("pointermove", (e) => {
		if (!last) return;
		turnBy((e.clientX - last[0]) * 0.02, (e.clientY - last[1]) * 0.01);
		last = [e.clientX, e.clientY];
	});
	for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (last = null));
	canvas.addEventListener("keydown", (e) => {
		const step = { ArrowLeft: [-0.2, 0], ArrowRight: [0.2, 0], ArrowUp: [0, -0.1], ArrowDown: [0, 0.1] }[e.key];
		if (!step) return;
		e.preventDefault();
		turnBy(step[0], step[1]);
	});
	draw();
	return (skin, cape, slim) => {
		worn = { skin: skin || plainSkin(), cape, slim };
		draw();
	};
}

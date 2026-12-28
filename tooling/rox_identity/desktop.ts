// Run `bun tooling/rox_identity/desktop.ts` after changing the mark or motion.
// Use --check to compare the checked-in packs without writing them.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { finishes } from "../../apps/web/src/lib/core/identity/finish";
import {
	errorInk,
	frame,
	pen,
	signatureMs,
	still,
} from "../../apps/web/src/lib/core/identity/motion";
import { spatial } from "../../apps/web/src/lib/core/identity/spatial";

const web = new URL("../../apps/web/", import.meta.url);
const out = new URL("tauri/src-tauri/src/desktop/activity/art/", web);
const check = process.argv.includes("--check");
const dockSize = 256;
const traySize = 36;
const inset = Math.round(dockSize * 0.1);

// One shared clock, independent of authentication, counters or alerts. Store
// each hold only once. Repeating sample indices let native timers sleep.
const frames: string[] = [];
const slots = 90;
const samples = Array.from({ length: slots }, (_, i) => {
	const path = frame("idle", (i * signatureMs) / slots);
	const index = frames.indexOf(path);
	return index < 0 ? frames.push(path) - 1 : index;
});
if (frames.length < 3) throw new Error("Missing identity loop");

const signals = {
	running: still("thinking"),
	upload: still("upload"),
	download: still("download"),
	waiting: "M36 25V75M64 25V75",
	success: still("success"),
	error: still("error"),
};

// A small independent badge preserves state without interrupting a letter.
// The monochrome template uses white as knockout coverage at composition time.
function badge(name: string, path: string, mode: "mono" | "tray" | "dock") {
	const mono = mode === "mono";
	const colors: Record<string, string> = {
		error: errorInk,
		waiting: "#745AA0",
		success: "#20816B",
	};
	const color = colors[name] ?? "#347CAE";
	const view = mono ? "10 10 80 80" : "0 0 100 100";
	// AppKit reserves the upper-right corner for the unread count. Keep
	// the Dock signal in the opposite margin, clear of the moving glyph.
	const transform = {
		mono: "translate(62 10) scale(.28)",
		tray: "translate(66 2) scale(.32)",
		dock: "translate(3 3) scale(.26)",
	}[mode];
	return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="${view}">
	<g transform="${transform}">
		<circle cx="50" cy="50" r="46" fill="${mono ? "black" : color}" stroke="white" stroke-width="8"/>
		<path d="${path}" fill="none" stroke="white" stroke-width="${mono ? 13 : 10}" stroke-linejoin="round" stroke-linecap="round"/>
	</g></svg>`);
}

// Black is the exact glyph, white the plate. The red channel then provides
// antialiasing coverage without any baked-in shading inside the letters.
function tile(path: string, mono: boolean) {
	const view = mono ? "10 10 80 80" : "0 0 100 100";
	const plate = `<rect width="100" height="100" rx="${spatial.radius}" fill="white"/>`;
	return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="${view}">
	${mono ? "" : plate}
	<path d="${path}" fill="none" stroke="black" stroke-width="${pen}" stroke-linecap="round" stroke-linejoin="round"/>
	</svg>`);
}

const dock: Buffer[] = [];
const offsets = [0];
const tray: Buffer[] = [];
const template: Buffer[] = [];

async function capture(svg: Buffer, mono: Buffer, dockOverlay?: Buffer) {
	const image = dockOverlay
		? sharp(dockOverlay).ensureAlpha()
		: sharp(svg).resize(dockSize - 2 * inset).ensureAlpha().extend({
			top: inset,
			bottom: inset,
			left: inset,
			right: inset,
			background: "#00000000",
		});
	const png = await image.png({ compressionLevel: 9 }).toBuffer();
	dock.push(png);
	offsets.push(offsets[offsets.length - 1] + png.length);
	tray.push(await sharp(svg).resize(traySize).ensureAlpha().raw().toBuffer());
	template.push(
		await sharp(mono).resize(traySize).ensureAlpha().raw().toBuffer(),
	);
}

for (const path of frames) await capture(tile(path, false), tile(path, true));
const badgeIds: string[] = [];
for (const [name, path] of Object.entries(signals)) {
	badgeIds.push(
		`pub(super) const ${name.toUpperCase()}: usize = ${dock.length};`,
	);
	await capture(
		badge(name, path, "tray"),
		badge(name, path, "mono"),
		badge(name, path, "dock"),
	);
}

function rgb(hex: string) {
	if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error("Expected a hex color");
	return "[" + Buffer.from(hex.slice(1), "hex").join(", ") + "]";
}
const glass = (["clear", "frost", "prism"] as const).map((name) => {
	const p = finishes[name];
	return `pub(super) const ${name.toUpperCase()}: super::glass::Finish = super::glass::Finish {
    sky: ${rgb(p.sky)},
    base: ${rgb(p.base)},
    ink: ${rgb(p.ink)},
    opacity: ${p.opacity},
};`;
});

// Emit complete Rust items so regeneration needs no host Rust toolchain.
function array(values: number[]) {
	const lines = ["   "];
	for (const n of values) {
		const item = ` ${n},`;
		if (lines[lines.length - 1].length + item.length > 100) lines.push("   ");
		lines[lines.length - 1] += item;
	}
	return lines.join("\n");
}
const index = `// Generated by bun tooling/rox_identity/desktop.ts.
pub(super) const TRAY_SIZE: u32 = ${traySize};
pub(super) const PERIOD_MS: u64 = ${signatureMs};
pub(super) const SAMPLES: &[usize] = &[
${array(samples)}
];
${badgeIds.join("\n")}
${glass.join("\n")}
#[cfg(any(target_os = "macos", test))]
pub(super) const DOCK_OFFSETS: &[usize] = &[
${array(offsets)}
];
`;

function emit(name: string, data: Buffer) {
	const url = new URL(name, out);
	if (check) {
		if (!readFileSync(url).equals(data))
			throw new Error(`Stale artwork: ${name}`);
	} else {
		writeFileSync(url, data);
	}
}
if (!check) mkdirSync(out, { recursive: true });
emit("dock.bin", Buffer.concat(dock));
emit("tray.rgba", Buffer.concat(tray));
emit("template.rgba", Buffer.concat(template));
emit("tracks.rs", Buffer.from(index));
console.log(
	`${frames.length} frames + ${badgeIds.length} status overlays in ${fileURLToPath(out)}`,
);

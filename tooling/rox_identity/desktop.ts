// Run `bun tooling/rox_identity/desktop.ts` after changing the mark or motion.
// Use --check to compare the checked-in packs without writing them.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { finishes } from "../../apps/web/src/lib/core/identity/finish";
import {
	errorInk,
	frame,
	initial,
	introMs,
	pen,
	thinkingMs,
	transferMs,
} from "../../apps/web/src/lib/core/identity/motion";

const web = new URL("../../apps/web/", import.meta.url);
const out = new URL("tauri/src-tauri/src/desktop/activity/art/", web);
// The native shader uses the plate and ink's disjoint red ranges as
// coverage data. Keep the encoding separate from the translucent launcher.
const master = readFileSync(new URL("desktop-mask.svg", import.meta.url), "utf8");
const check = process.argv.includes("--check");
const dockSize = 256;
const traySize = 36;
const inset = Math.round(dockSize * 0.1);
if (
	!master.includes(`stroke-width="${pen}"`) ||
	master.match(/<path /g)?.length !== 1
) {
	throw new Error("Expected the shared single-path launcher artwork");
}

type Sample = { d: string; error?: boolean };
const frames: Sample[] = [];
const tracks: string[] = [];
function track(
	name: string,
	duration: number,
	count: number,
	draw: (ms: number) => string,
) {
	const samples = Array.from({ length: count }, (_, i) => {
		const d = draw((i * duration) / count);
		const error = name === "error";
		const id = frames.findIndex((item) => item.d === d && item.error === error);
		return id >= 0 ? id : frames.push({ d, error }) - 1;
	});
	tracks.push(
		`pub(super) const ${name.toUpperCase()}: (u64, &[usize]) = (${duration}, &[${samples}]);`,
	);
}

// Sampling includes the first pose so the same tracks serve reduced motion.
track("idle", 1, 1, () => initial);
track("intro", introMs, 42, (ms) => frame("intro", ms));
track("running", thinkingMs, 56, (ms) => frame("thinking", ms));
for (const direction of ["upload", "download"] as const) {
	track(direction, transferMs, 16, (ms) => frame(direction, ms));
}

// One accent on arrival. Only move the centreline, never scale the pen.
// Each signal reads correctly on the first frame and lands back there.
function pulse(t: number) {
	return Math.sin(Math.PI * Math.min(1, Math.max(0, t))) ** 2;
}
track("waiting", 560, 12, (ms) => {
	const left = 8 * pulse(ms / 390);
	const right = 8 * pulse((ms - 140) / 390);
	return `M36 ${25.1 + left}V${74.9 - left}M64 ${25.1 + right}V${74.9 - right}`;
});
track("success", 450, 10, (ms) => {
	if (ms === 0) return frame("success", 0);
	const lift = 6 * pulse(ms / 450);
	const tip = 5 * pulse((ms - 60) / 360);
	return `M25.1 ${51 - lift}L42 ${68 - lift}L${74.9 + tip / 2} ${34 - tip}`;
});
track("error", 360, 8, (ms) => {
	if (ms === 0) return frame("error", 0);
	const dip = 5 * pulse(ms / 360);
	return `M50 ${25.1 + dip}V${54 + dip / 2}M50 74V74.9`;
});

function tile({ d, error }: Sample) {
	// The resting pose shares the launch contour. Its palette is applied in Rust.
	const svg =
		d === initial ? master : master.replace(/ d="[^"]+"/, ` d="${d}"`);
	return Buffer.from(error ? svg.replace("url(#coverage)", errorInk) : svg);
}

// A sparse mask follows the design's centreline. The desktop never parses
// SVG or guesses the amount of progress from a frame number or pixel colour.
async function progressMask() {
	const path = master.match(/<path [^>]+\/>/)?.[0];
	if (!path || dockSize !== 256)
		throw new Error("Expected the 256px Dock grid");
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 100 100">
        ${path.replace('stroke="inherit"', 'stroke="white"')}</svg>`;
	const size = dockSize - inset * 2;
	const alpha = await sharp(Buffer.from(svg))
		.resize(size)
		.ensureAlpha()
		.extractChannel("alpha")
		.raw()
		.toBuffer();
	const mask: number[] = [];
	for (const [index, coverage] of alpha.entries()) {
		if (!coverage) continue;
		const px = index % size;
		const py = Math.floor(index / size);
		const x = ((px + 0.5) * 100) / size;
		const y = ((py + 0.5) * 100) / size;
		let lane: number;
		let phase: number;
		if (x <= 30.2) {
			lane = 0;
			phase = (80 - y) / 60;
		} else if (y > 57.84) {
			lane = 2;
			phase = (x + y - 110) / 47;
		} else {
			// Two straight runs joined by a semicircle around the counter.
			lane = 1;
			const run = 61.08 - 30.2;
			const radius = 13.82;
			const length = 2 * run + Math.PI * radius;
			if (x > 61.08) {
				phase =
					(run + radius * (Math.atan2(y - 38.92, x - 61.08) + Math.PI / 2)) /
					length;
			} else {
				phase = (x - 30.2) / length;
				if (y > 38.92) phase = 1 - phase;
			}
		}
		// Thresholds are exclusive: 0% dims the entire stroke and 100% fills it.
		mask.push(
			px + inset,
			py + inset,
			lane,
			Math.min(99, Math.max(0, Math.floor(phase * 100))),
			coverage,
		);
	}
	return Buffer.from(mask);
}

const dock: Buffer[] = [];
const offsets = [0];
const tray: Buffer[] = [];
const template: Buffer[] = [];
for (const sample of frames) {
	const svg = tile(sample);
	const png = await sharp(svg)
		.resize(dockSize - 2 * inset)
		.ensureAlpha()
		.extend({
			top: inset,
			bottom: inset,
			left: inset,
			right: inset,
			background: "#00000000",
		})
		.png({ compressionLevel: 9 })
		.toBuffer();
	dock.push(png);
	offsets.push(offsets[offsets.length - 1] + png.length);
	tray.push(await sharp(svg).resize(traySize).ensureAlpha().raw().toBuffer());

	// AppKit tints template alpha to match the menu bar's appearance.
	const mono = `<svg xmlns="http://www.w3.org/2000/svg" width="36" height="36" viewBox="10 10 80 80">
    <path d="${sample.d}" fill="none" stroke="black" stroke-width="${pen}"
          stroke-linecap="round" stroke-linejoin="round"/>
  </svg>`;
	template.push(
		await sharp(Buffer.from(mono))
			.resize(traySize)
			.ensureAlpha()
			.raw()
			.toBuffer(),
	);
}

// The native player applies the shared finish to the sampled silhouettes.
// A handful of palette values replaces three complete sets of PNGs.
function rgb(hex: string) {
	if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error("Expected a hex color");
	return "[" + Buffer.from(hex.slice(1), "hex").join(",") + "]";
}
const glass = (["clear", "frost", "prism"] as const).map((name) => {
	const p = finishes[name];
	return `pub(super) const ${name.toUpperCase()}: super::glass::Finish =
        super::glass::Finish { sky: ${rgb(p.sky)}, base: ${rgb(p.base)},
        shade: ${rgb(p.shade)}, specular: ${rgb(p.specular)}, opacity: ${p.opacity} };`;
});

const index = `// Generated by bun tooling/rox_identity/desktop.ts.
pub(super) const TRAY_SIZE: u32 = ${traySize};
${tracks.join("\n")}
${glass.join("\n")}
#[cfg(any(target_os = "macos", test))]
pub(super) const DOCK_OFFSETS: &[usize] = &[${offsets}];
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
emit("progress.bin", await progressMask());
emit("tray.rgba", Buffer.concat(tray));
emit("template.rgba", Buffer.concat(template));
emit(
	"tracks.rs",
	execFileSync("rustfmt", ["--edition", "2024", "--emit", "stdout"], {
		input: index,
	}),
);
console.log(`${frames.length} distinct frames in ${fileURLToPath(out)}`);

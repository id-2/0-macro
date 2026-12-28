// The website deploys independently. Sample the app's motion at design time
// and reuse the launcher's artwork without importing the web app at runtime.
import { readFileSync, writeFileSync } from "node:fs";
import {
	frame,
	introMs,
	pen,
} from "../../apps/web/src/lib/core/identity/motion";

const master = readFileSync(
	new URL("../../apps/web/public/rox-mark.svg", import.meta.url),
	"utf8",
);
const form = master.match(/<path id="form" ([^>]+) d="([^"]+)"\/>/);
if (
	!form?.[1].includes(`stroke-width="${pen}"`) ||
	!master.includes('width="1024" height="1024"')
) {
	throw new Error(
		"Expected the shared launcher artwork with a single reusable contour",
	);
}

function scaled(size: number) {
	return master.replace(
		'width="1024" height="1024"',
		`width="${size}" height="${size}"`,
	);
}

function emit(path: string, svg: string) {
	const file = new URL(`../../apps/marketing/${path}`, import.meta.url);
	if (process.argv.includes("--check")) {
		if (readFileSync(file, "utf8") !== svg) {
			throw new Error(`Stale ${path}. Run bun tooling/rox_identity/export.ts`);
		}
		return;
	}
	writeFileSync(file, svg);
}

// Motion is opt-in. Browsers without media queries or SMIL see the exact
// master drawing. All relief layers reference one animated geometry.
const steps = 60;
const samples = Array.from({ length: steps + 1 }, (_, i) =>
	frame("intro", (introMs * i) / steps).replace(/\d+\.\d+/g, (value) =>
		String(Math.round(Number(value) * 10) / 10),
	),
);
const intro = scaled(192).replace(
	form[0],
	`<style>.motion{display:none}@media(prefers-reduced-motion:no-preference){.motion{display:inline}.rest{display:none}}</style>
    <g id="form" ${form[1]}>
      <path class="rest" d="${form[2]}"/>
      <path class="motion" d="${form[2]}">
        <animate attributeName="d" dur="${introMs}ms" values="${samples.join(";")}"/>
      </path>
    </g>`,
);
emit("public/rox-intro.svg", intro);
// The agent appears in a row of circular portraits.
emit(
	"src/assets/people/macro-agent.svg",
	scaled(32).replace(/rx="[^"]+"/g, 'rx="50"'),
);

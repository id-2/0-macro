// bun tooling/rox_identity/products.ts <empty-output-directory>
import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { materials } from "../../apps/web/src/lib/core/identity/finish";
import { presetNames, presets } from "../../apps/web/src/lib/core/identity/flow";
import { sections } from "../../apps/web/src/lib/core/identity/motion";
import {
	productSvg,
	products,
} from "../../apps/web/src/lib/core/identity/products";

const output = process.argv[2];
if (!output) throw new Error("Specify a new or empty output directory.");
if (
	products.length !== Object.keys(sections).length ||
	products.some((id) => !sections[id])
)
	throw new Error("Each product needs a motion track and a glyph.");
mkdirSync(output, { recursive: true });
if (readdirSync(output).length)
	throw new Error("Output directory must be empty.");
const manifest = [];
for (const material of materials) {
	const dir = join(output, material);
	mkdirSync(dir);
	writeFileSync(join(dir, "rox.svg"), productSvg(material));
	for (const key of presetNames) {
		writeFileSync(
			join(dir, `rox-${key.toLowerCase()}.motion.svg`),
			productSvg(material, undefined, true, presets[key]),
		);
	}
	for (const product of products) {
		const name = `${material}/${product}`;
		const still = `${name}.svg`;
		const motion = `${name}.motion.svg`;
		writeFileSync(join(output, still), productSvg(material, product));
		writeFileSync(join(output, motion), productSvg(material, product, true));
		manifest.push({ material, product, still, motion });
	}
}
writeFileSync(
	join(output, "manifest.json"),
	`${JSON.stringify({ version: 1, entries: manifest }, null, 2)}\n`,
);

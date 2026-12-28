// Local acceptance checks. No deployment or hosted workflow is invoked.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const web = fileURLToPath(new URL("../../apps/web/", import.meta.url));
const marketing = fileURLToPath(new URL("../../apps/marketing/", import.meta.url));
const checks = [
	["Launchers", root, "node", "apps/web/tauri/src-tauri/icons/regenerate.cjs", "--check"],
	["Web and site", root, "bun", "tooling/rox_identity/export.ts", "--check"],
	["Dock frames", root, "bun", "tooling/rox_identity/desktop.ts", "--check"],
	["Spatial data", root, "bun", "tooling/rox_identity/spatial.ts", "--check"],
	[
		"Activity and motion", web, "bun", "run", "test", "--",
		"src/lib/core/identity/favicon.test.ts",
		"src/features/auth/views/auth-view.test.tsx",
		"src/features/theme/signals/rox-mark.test.ts",
		"src/lib/tauri/navigation.test.ts",
		"src/lib/tauri/desktop-activity.test.ts",
		"src/lib/core/agent-session/session-turn.test.ts",
		"src/lib/core/component/UploadProgress/uploadProgress.test.ts",
		"src/components/app/useDesktopActivity.test.ts",
		"src/components/app/useDockBadge.test.ts",
		"src/features/block-agent/context/create-agent-session.test.tsx",
		"src/lib/queries/agent-session/list-sync.test.ts",
		"src/lib/i18n", "--maxWorkers=2",
	],
	["Browser", web, "just", "test-functional", "rox-identity.spec.ts"],
	["Browser types", web, "bun", "run", "type-check:functional"],
	["Website types", marketing, "bun", "run", "type-check"],
	["Website prerender and SEO", marketing, "bun", "run", "build"],
	["App types", web, "bun", "run", "type-check"],
];

const failures = [];
for (const [name, cwd, tool, ...args] of checks) {
	console.log(`\nRunning ${name}`);
	const result = spawnSync(tool, args, { cwd, stdio: "inherit" });
	if (result.error) console.error(result.error.message);
	if (result.status !== 0) failures.push(name);
}
if (failures.length) {
	console.error("Failed or unavailable", failures.join(", "));
	process.exitCode = 1;
} else {
	console.log(`All ${checks.length} local checks passed.`);
}

// Offline-capable Apple verification after the local toolchain is installed.
// No signing, release recipes, simulator installation or uploads.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const web = join(root, "apps/web");
const src = join(web, "tauri/src-tauri");
const apple = join(src, "gen/apple");
const store = join(web, "tauri/ios_push_plugin/store");
const [mode, bundle, ...extra] = process.argv.slice(2);
if (extra.length || !(mode === undefined || (mode === "--simulator" && !bundle)
    || (mode === "--signed" && bundle?.endsWith(".app")))) {
	throw new Error("Usage: bun tooling/rox_identity/check-apple.mjs [--simulator | --signed PATH.app]");
}

const host = JSON.parse(readFileSync(join(src, "tauri.conf.json"), "utf8")).identifier;
const release = JSON.parse(readFileSync(join(src, "tauri.ios.conf.json"), "utf8"));
const group = `group.${host}`;
const extensions = ["ShareExtension", "NotificationServiceExtension", "RoxWidgets"];

function plist(file, input) {
	const json = execFileSync("/usr/bin/plutil", ["-convert", "json", "-o", "-", "--", file], {
		encoding: "utf8", input,
	});
	return JSON.parse(json);
}

function checkGroup(entitlements, label) {
	assert.ok(entitlements["com.apple.security.application-groups"]?.includes(group),
		`${label} must share the host App Group`);
}

function checkMetadata(folder, extension, built) {
	const info = plist(join(folder, "Info.plist"));
	assert.equal(info.CFBundleShortVersionString, release.version, folder);
	assert.equal(info.CFBundleVersion, release.bundle.iOS.bundleVersion, folder);
	const id = extension ? `${host}.${extension}` : host;
	if (built) assert.equal(info.CFBundleIdentifier, id, folder);
	if (!extension) assert.equal(info.NSSupportsLiveActivities, true, folder);
	if (extension === "RoxWidgets") {
		assert.equal(info.NSExtension?.NSExtensionPointIdentifier, "com.apple.widgetkit-extension");
	}
	if (built && mode === "--signed") {
		execFileSync("/usr/bin/codesign", ["--verify", "--strict", folder]);
		if (!extension || extension === "RoxWidgets" || extension === "ShareExtension") {
			const data = execFileSync("/usr/bin/codesign", ["-d", "--entitlements", "-", folder]);
			checkGroup(plist("-", data), id);
		}
	}
}

function checkBundle(app) {
	checkMetadata(app, null, true);
	for (const name of extensions) {
		checkMetadata(join(app, "PlugIns", `${name}.appex`), name, true);
	}
	console.log("Host and all three embedded extensions passed bundle checks.");
}

const project = readFileSync(join(apple, "app.xcodeproj/project.pbxproj"), "utf8");
const ids = new Set(Array.from(project.matchAll(/PRODUCT_BUNDLE_IDENTIFIER = "?([^";]+)"?;/g), m => m[1]));
if (![host, `${host}.ShareExtension`, `${host}.NotificationServiceExtension`].every(id => ids.has(id))) {
	console.warn("Ordinary project IDs differ from the widget overlay. Compare the last signed archive before a standard release.");
}

if (mode === "--signed") {
	checkBundle(resolve(bundle));
} else {
	checkMetadata(join(apple, "app_iOS"), null, false);
	for (const name of extensions) checkMetadata(join(apple, name), name, false);
	for (const name of ["app_iOS", "ShareExtension", "RoxWidgets"]) {
		checkGroup(plist(join(apple, name, `${name}.entitlements`)), name);
	}
	execFileSync("bun", ["tooling/rox_identity/spatial.ts", "--check"], { cwd: root, stdio: "inherit" });
	execFileSync("swift", ["test", "--package-path", store], { stdio: "inherit" });
	execFileSync("swift", ["build", "--package-path", store, "--target", "RoxSpatial"], { stdio: "inherit" });
	if (mode === "--simulator") {
		execFileSync("just", ["ios-widgets", "ios-build-sim"], { cwd: web, stdio: "inherit" });
		const out = join(apple, "build/arm64-sim");
		const apps = readdirSync(out).filter(name => name.endsWith(".app"));
		assert.equal(apps.length, 1, "Expected exactly one simulator app in build/arm64-sim");
		checkBundle(join(out, apps[0]));
	}
}

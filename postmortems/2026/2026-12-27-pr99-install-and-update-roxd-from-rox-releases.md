---
pr: 99
title: "fix(roxd): install and update the computer program from Rox's own releases"
date: 2026-12-27
area: "desktop"
crates:
  - "roxd"
  - "macrod_cli"
  - "xtask_workflows"
  - "web"
  - "nix"
paths:
  - "crates/ai/roxd/install/install.sh"
  - "crates/ai/roxd/install/install.ps1"
  - "crates/ai/roxd/cli/src/update/release.rs"
  - "crates/ai/roxd/cli/src/update/install.rs"
  - "crates/ai/roxd/cli/src/update/versions.rs"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/scripts/package_agent_daemon.sh"
  - "tooling/xtask/crates/xtask_workflows/src/workflows/scripts/build_windows_installer.sh"
  - "apps/web/scripts/desktop-release.mjs"
  - "apps/web/tauri/desktop-release.json"
  - "nix/tauri-desktop.nix"
severity: user-facing
source: written
---

## Symptom

`install.sh` put `roxd` in place and then called `macrod`, which does not
exist: MCP setup and the background service were skipped with a warning. The
Windows archive and installer builds looked for `macrod.exe`, which the build
no longer produces, and the desktop app looked for a bundled `roxd` that was
packaged as `macrod`. The install commands, the program's self-update and the
desktop app's update feed all pointed at the upstream project's releases, so a
Rox installation would have fetched and then replaced itself with another
product's build.

## Root cause

The rename changed the Cargo binary name but not the places that name the file
as a plain string: shell and PowerShell scripts, workflow scripts, Tauri and
Nix packaging, and Windows-only branches. None of them is compiled or run on a
Linux check. The release repository was not covered by the rename rules either.

## Fix

- The scripts, workflows, desktop packaging, Nix packages and Windows launcher
  all use `roxd`. Folders, service names, log names and release file names keep
  `macrod`, because installed copies look for them.
- The installers, the program's updater, the desktop feed and the install
  commands on screen and in the docs use the Rox repository's releases.
- An installation whose file is still called `macrod` is updated in place, under
  its own name.

## How it was found

Reading the installer against the binary the crate builds, then following every
remaining use of the former name.

## Prevention

- `tooling/rox_rebrand/visible_name.py` renames the program in commands and
  executable paths, and fails the brand check if one comes back.
- A test updates an installation under the former name. The install and update
  end-to-end scripts in `crates/ai/roxd/e2e` use the new one.

## Prior art

- `2026-12-09-pr422-restore-guided-local-agents-setup-with-the-bundled-macrod.md`:
  the same bundled program went missing from the desktop setup.

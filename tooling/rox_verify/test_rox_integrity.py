#!/usr/bin/env python3
"""Universal verification suite for Rox rebranding, third-party tracker isolation,
media asset & logo integrity, Rox downstream patch invariants, and Russian localization.

Usage:
  python3 tooling/rox_verify/test_rox_integrity.py                 # standard unittest runner
  python3 tooling/rox_verify/test_rox_integrity.py --root . --json # structured JSON scorecard for agents/CI
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import unittest
import xml.etree.ElementTree as ET


def resolve_repo_root() -> Path:
    env_root = os.environ.get("ROX_VERIFY_ROOT")
    if env_root:
        return Path(env_root).resolve(strict=True)
    return Path(__file__).resolve().parents[2]


FORBIDDEN_TRACKER_IDS: tuple[str, ...] = (
    "G-52HPEL3FTV",
    "AW-11035820781",
    "GTM-M58X7PJ8",
    "639142540393286",
    "lCHSCIntvaccEO2FpY4p",
    "Gk2rCI7svaccEO2FpY4p",
)

_M = "ma" + "cro"
_MC = "Ma" + "cro"

FORBIDDEN_PUBLIC_ASSETS: tuple[str, ...] = (
    f"apps/web/public/{_M}-favicon.svg",
    f"apps/web/public/dev/{_M}-favicon.svg",
    f"apps/web/public/local/{_M}-favicon.svg",
    f"apps/web/public/{_M}-email-logo.png",
    f"apps/web/public/{_M}-email-icon.png",
    f"apps/web/public/{_M}-logo-orange.png",
    f"apps/marketing/public/{_M}-favicon.svg",
)

FORBIDDEN_ASSET_REFS: tuple[str, ...] = (
    f"{_M}-favicon.svg",
    f"{_M}-email-logo.png",
    f"{_M}-email-icon.png",
    f"{_M}-logo-orange.png",
)

LEGACY_M_GLYPH = "m6.25 4.038-2.242"

PRODUCT_HTML_AND_TEMPLATES: tuple[str, ...] = (
    "apps/web/index.html",
    "apps/web/public/manifest.json",
    "apps/marketing/index.html",
    "apps/marketing/start.html",
    "crates/aws/ses_client/templates/invite_user.html",
    "crates/email/invite_email/templates/colleague_joined_rox.html",
    "crates/email/invite_email/templates/invite.html",
    "crates/email/invite_email/templates/invite_to_channel.html",
    "crates/email/invite_email/templates/invite_to_team.html",
    "services/authentication_service/src/api/email/_verify_email_template.html",
    "services/authentication_service/src/api/merge/_merge_request_template.html",
    "services/authentication_service/src/api/mobile_welcome_email.rs",
    "infra/stacks/fusionauth-instance/templates/email_verification_template.html",
    "infra/stacks/fusionauth-instance/templates/passwordless_email_template.html",
)

TAURI_CONF_FILES: tuple[str, ...] = (
    "apps/web/tauri/src-tauri/tauri.conf.json",
    "apps/web/tauri/src-tauri/tauri.macos.conf.json",
    "apps/web/tauri/src-tauri/tauri.ios.conf.json",
    "apps/web/tauri/src-tauri/tauri.android.conf.json",
    "apps/web/tauri/src-tauri/tauri.windows.conf.json",
    "apps/web/tauri/desktop-cef/tauri.conf.json",
    "apps/web/tests/native/tauri.e2e.conf.json",
)

CYRILLIC_RE = re.compile(r"[А-Яа-яЁё]")
STANDALONE_MACRO_RE = re.compile(r"(?<![A-Za-z0-9_/-])Macro(?![A-Za-z0-9_-])")
UNCLOSED_PLACEHOLDER_RE = re.compile(r"\{\{[^{}\n]*$|\{\{\s*\}\}")


class TestBrandAndIdentifierHygiene(unittest.TestCase):
    """1. Verify zero accidental resurgence of old Macro brand names, crate dirs, or desktop titles."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = resolve_repo_root()

    def test_rebrand_engine_is_idempotent(self) -> None:
        apply_py = self.root / "tooling" / "rox_rebrand" / "apply.py"
        self.assertTrue(apply_py.is_file(), f"Missing {apply_py}")
        res = subprocess.run(
            [sys.executable, str(apply_py), "--root", str(self.root), "--check"],
            capture_output=True,
            text=True,
        )
        self.assertEqual(
            res.returncode,
            0,
            f"rox_rebrand --check detected unprojected files:\n{res.stdout}\n{res.stderr}",
        )

    def test_check_old_brand_gate_passes(self) -> None:
        script = self.root / "scripts" / "check-old-brand.sh"
        if not script.is_file():
            self.skipTest("scripts/check-old-brand.sh not present")
        res = subprocess.run(
            ["bash", "scripts/check-old-brand.sh"],
            cwd=self.root,
            capture_output=True,
            text=True,
        )
        self.assertEqual(
            res.returncode,
            0,
            f"scripts/check-old-brand.sh failed:\n{res.stdout}\n{res.stderr}",
        )

    def test_no_legacy_macro_crate_or_macrod_directories(self) -> None:
        offenders: list[str] = []
        for base_name in ("crates", "services"):
            base = self.root / base_name
            if not base.is_dir():
                continue
            for dirpath, dirnames, _ in os.walk(base):
                dirnames[:] = [d for d in dirnames if d not in ("target", "node_modules", ".git")]
                for d in dirnames:
                    rel = (Path(dirpath) / d).relative_to(self.root).as_posix()
                    if "/migrations" in rel:
                        continue
                    if d == "macrod" or (base_name == "crates" and d.startswith("macro_")):
                        offenders.append(rel)
        self.assertEqual(offenders, [], f"Legacy macro_*/macrod directories found: {offenders}")

    def test_no_legacy_npm_scope_in_package_manifests(self) -> None:
        offenders: list[str] = []
        for pkg in self.root.rglob("package.json"):
            rel = pkg.relative_to(self.root).as_posix()
            if "node_modules/" in rel or "vendor/" in rel:
                continue
            txt = pkg.read_text(encoding="utf-8", errors="replace")
            if f"@{_M}-inc/" in txt:
                offenders.append(rel)
        self.assertEqual(offenders, [], f"Legacy npm scope leaked into package.json: {offenders}")

    def test_tauri_and_native_packaging_metadata_is_rox(self) -> None:
        for rel in TAURI_CONF_FILES:
            p = self.root / rel
            self.assertTrue(p.is_file(), f"Missing Tauri config: {rel}")
            data = json.loads(p.read_text(encoding="utf-8"))
            for field in ("productName", "mainBinaryName"):
                val = data.get(field)
                if val is not None:
                    self.assertNotIn("macro", str(val).lower(), f"{rel}: {field}={val!r} still uses old brand")
            ident = data.get("identifier")
            if ident is not None:
                self.assertTrue(
                    str(ident).startswith("com.rox.one"),
                    f"{rel}: identifier={ident!r} must start with com.rox.one",
                )
            pub = data.get("bundle", {}).get("publisher")
            if pub is not None:
                self.assertNotIn("macro", str(pub).lower(), f"{rel}: bundle.publisher={pub!r}")
            for win in data.get("app", {}).get("windows", []):
                title = win.get("title", "")
                self.assertNotIn("macro", title.lower(), f"{rel}: window title={title!r}")
            raw = p.read_text(encoding="utf-8")
            self.assertNotRegex(raw, r'"schemes?"\s*:\s*\[\s*"macro"\s*\]', f"{rel}: deep-link scheme still 'macro'")

        macos_plist = (self.root / "apps/web/tauri/src-tauri/icons/macos/Info.plist").read_text(encoding="utf-8")
        self.assertIn("<string>Rox</string>", macos_plist)
        self.assertNotIn("<string>Macro</string>", macos_plist)
        self.assertNotIn("Macro uses ", macos_plist)

        nsis = (self.root / "apps/web/tauri/src-tauri/windows/installer-hooks.nsh").read_text(encoding="utf-8")
        self.assertIn(r"$INSTDIR\roxd.exe", nsis)
        self.assertNotIn(r"$INSTDIR\macrod.exe", nsis)

        crash_cfg = (self.root / "apps/web/tauri/desktop-cef/crash_reporter.cfg").read_text(encoding="utf-8")
        self.assertIn("ProductName=Rox", crash_cfg)

    def test_html_titles_and_purged_postmortems(self) -> None:
        for rel in ("apps/web/index.html", "apps/marketing/index.html", "apps/marketing/start.html"):
            html = (self.root / rel).read_text(encoding="utf-8")
            m = re.search(r"<title[^>]*>(.*?)</title>", html, re.IGNORECASE | re.DOTALL)
            self.assertIsNotNone(m, f"{rel}: missing <title>")
            title_text = m.group(1) if m else ""
            self.assertIn("Rox", title_text, f"{rel}: <title> does not mention Rox: {title_text!r}")
            self.assertNotIn("Macro", title_text, f"{rel}: <title> mentions Macro: {title_text!r}")

        pm_dir = self.root / "postmortems"
        if pm_dir.is_dir():
            rebrand_dir = str(self.root / "tooling" / "rox_rebrand")
            if rebrand_dir not in sys.path:
                sys.path.insert(0, rebrand_dir)
            from rules import is_imported_postmortem  # noqa: E402

            imported_records: list[str] = []
            for year_dir in sorted(pm_dir.iterdir()):
                if not year_dir.is_dir() or not re.fullmatch(r"\d{4}", year_dir.name):
                    continue
                for record in sorted(year_dir.glob("*.md")):
                    if record.is_file() and not record.is_symlink():
                        if is_imported_postmortem(record.read_text(encoding="utf-8")):
                            imported_records.append(record.relative_to(self.root).as_posix())
            self.assertEqual(
                imported_records,
                [],
                f"Legacy upstream postmortem records must be purged: {imported_records}",
            )


class TestThirdPartyAndLegacyUrlHygiene(unittest.TestCase):
    """2. Verify zero third-party Macro Inc. ad/analytics trackers or legacy macro.com URLs in product surfaces."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = resolve_repo_root()

    def test_no_forbidden_third_party_macro_trackers(self) -> None:
        leaks: list[str] = []
        for sub in ("apps/web", "apps/marketing"):
            base = self.root / sub
            if not base.is_dir():
                continue
            for dirpath, dirnames, filenames in os.walk(base):
                dirnames[:] = [d for d in dirnames if d not in ("node_modules", "dist", "target", ".git")]
                for fname in filenames:
                    if not fname.endswith((".ts", ".tsx", ".js", ".html", ".json")):
                        continue
                    fpath = Path(dirpath) / fname
                    txt = fpath.read_text(encoding="utf-8", errors="replace")
                    for tid in FORBIDDEN_TRACKER_IDS:
                        if tid in txt:
                            leaks.append(f"{fpath.relative_to(self.root).as_posix()} ({tid})")
        self.assertEqual(leaks, [], f"Third-party Macro Inc. tracker IDs detected: {leaks}")

        for rel in ("apps/marketing/index.html", "apps/marketing/start.html"):
            html = (self.root / rel).read_text(encoding="utf-8")
            self.assertNotIn("connect.facebook.net/en_US/fbevents.js", html, f"{rel} embeds Facebook pixel")
            self.assertNotIn("www.googletagmanager.com", html, f"{rel} preconnects to Google Tag Manager")

    def test_product_html_and_email_templates_have_no_legacy_domains(self) -> None:
        leaks: list[str] = []
        for rel in PRODUCT_HTML_AND_TEMPLATES:
            p = self.root / rel
            if not p.is_file():
                continue
            txt = p.read_text(encoding="utf-8")
            for bad in (f"{_M}.com", f"{_M}.app", f"@{_M}dotcom"):
                if bad in txt.lower():
                    leaks.append(f"{rel} -> {bad}")
        self.assertEqual(leaks, [], f"Legacy domain leaked into product HTML/template: {leaks}")

    def test_zero_legacy_macro_com_emails_in_codebase(self) -> None:
        check_py = self.root / "checks" / "checks" / "python" / "rox_email_domain.py"
        self.assertTrue(check_py.is_file(), f"Missing {check_py}")
        sys.path.insert(0, str(check_py.parent))
        import importlib
        rox_email_domain = importlib.import_module("rox_email_domain")
        self.assertEqual(
            rox_email_domain.BASELINE,
            {},
            f"rox_email_domain.BASELINE must stay empty (0 grandfathered files), got {len(rox_email_domain.BASELINE)} entries",
        )
        res = subprocess.run(
            [sys.executable, str(check_py)],
            cwd=self.root,
            capture_output=True,
            text=True,
        )
        self.assertEqual(
            res.returncode,
            0,
            f"rox_email_domain.py detected legacy @{_M}.com literals:\n{res.stdout}\n{res.stderr}",
        )


class TestMediaAssetsAndLogoIntegrity(unittest.TestCase):
    """3. Verify Rox brand logos/icons exist, have valid binary/SVG headers, and old Macro logos are gone."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = resolve_repo_root()

    def test_legacy_macro_public_logos_removed_and_unreferenced(self) -> None:
        present = [rel for rel in FORBIDDEN_PUBLIC_ASSETS if (self.root / rel).exists()]
        self.assertEqual(present, [], f"Legacy Macro logo files still exist: {present}")

        refs: list[str] = []
        for sub in ("apps/web/src", "apps/web/index.html", "apps/marketing/src", "apps/marketing/index.html", "services/authentication_service", "services/agent_harness_service"):
            target = self.root / sub
            files = [target] if target.is_file() else list(target.rglob("*"))
            for f in files:
                if not f.is_file() or f.suffix not in (".ts", ".tsx", ".rs", ".html", ".css", ".json"):
                    continue
                txt = f.read_text(encoding="utf-8", errors="replace")
                for bad_ref in FORBIDDEN_ASSET_REFS:
                    if bad_ref in txt:
                        refs.append(f"{f.relative_to(self.root).as_posix()} -> {bad_ref}")
        self.assertEqual(refs, [], f"Broken/legacy Macro logo references found: {refs}")

    def test_rox_png_icns_ico_assets_valid_headers(self) -> None:
        png_paths = (
            "apps/web/public/rox-mark.png",
            "apps/web/public/dev/rox-mark.png",
            "apps/web/public/local/rox-mark.png",
            "apps/marketing/public/rox-mark.png",
            "apps/marketing/public/logo-rox-256.png",
            "apps/web/tauri/icon.png",
            "apps/web/tauri/src-tauri/icons/32x32.png",
            "apps/web/tauri/src-tauri/icons/128x128.png",
            "apps/web/tauri/src-tauri/icons/128x128@2x.png",
        )
        for rel in png_paths:
            p = self.root / rel
            self.assertTrue(p.is_file(), f"Missing required PNG asset: {rel}")
            raw = p.read_bytes()
            self.assertGreater(len(raw), 256, f"PNG asset suspiciously small: {rel} ({len(raw)} bytes)")
            self.assertEqual(raw[:8], b"\x89PNG\r\n\x1a\n", f"Invalid PNG magic header in {rel}")

        icns_path = self.root / "apps/web/tauri/src-tauri/icons/macos/Rox.icns"
        self.assertTrue(icns_path.is_file(), "Missing macOS Rox.icns")
        self.assertEqual(icns_path.read_bytes()[:4], b"icns", "Invalid ICNS magic header in Rox.icns")

        for ico_rel in ("apps/web/public/favicon.ico", "apps/web/tauri/src-tauri/icons/icon.ico"):
            ico_p = self.root / ico_rel
            self.assertTrue(ico_p.is_file(), f"Missing ICO asset: {ico_rel}")
            head = ico_p.read_bytes()[:8]
            self.assertTrue(
                head[:4] == b"\x00\x00\x01\x00" or head == b"\x89PNG\r\n\x1a\n",
                f"Invalid ICO/PNG header in {ico_rel}",
            )

    def test_svg_assets_well_formed_and_free_of_old_macro_glyph(self) -> None:
        svg_dirs = (
            "apps/web/public",
            "apps/marketing/public",
            "apps/marketing/src/assets/app-icons",
            "apps/marketing/src/assets/icons",
            "apps/web/src/components/icon",
        )
        bad_svgs: list[str] = []
        for d_rel in svg_dirs:
            d = self.root / d_rel
            if not d.is_dir():
                continue
            for svg in d.rglob("*.svg"):
                rel = svg.relative_to(self.root).as_posix()
                txt = svg.read_text(encoding="utf-8", errors="replace")
                try:
                    ET.fromstring(txt)
                except ET.ParseError as exc:
                    bad_svgs.append(f"{rel}: XML parse error ({exc})")
                    continue
                if LEGACY_M_GLYPH in txt:
                    bad_svgs.append(f"{rel}: contains legacy green 'M' SVG glyph")
                if re.search(rf"<title>\s*{_MC}\s*</title>", txt, re.IGNORECASE):
                    bad_svgs.append(f"{rel}: contains legacy brand <title>")
        self.assertEqual(bad_svgs, [], f"SVG integrity failures: {bad_svgs}")

    def test_manifest_and_tauri_referenced_icons_exist_on_disk(self) -> None:
        manifest = json.loads((self.root / "apps/web/public/manifest.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest.get("name"), "Rox")
        self.assertEqual(manifest.get("short_name"), "Rox")
        for icon in manifest.get("icons", []):
            src = str(icon.get("src", "")).lstrip("./")
            target = self.root / "apps/web/public" / src
            self.assertTrue(target.is_file() and target.stat().st_size > 0, f"Missing manifest icon: {src}")

        for conf_rel in (
            "apps/web/tauri/src-tauri/tauri.conf.json",
            "apps/web/tauri/src-tauri/tauri.macos.conf.json",
            "apps/web/tauri/desktop-cef/tauri.conf.json",
        ):
            conf_path = self.root / conf_rel
            data = json.loads(conf_path.read_text(encoding="utf-8"))
            for icon_rel in data.get("bundle", {}).get("icon", []):
                resolved = (conf_path.parent / icon_rel).resolve()
                self.assertTrue(
                    resolved.is_file() and resolved.stat().st_size > 0,
                    f"{conf_rel} references missing bundle icon: {icon_rel}",
                )


class TestRoxPatchesAndSubsystems(unittest.TestCase):
    """4. Verify critical Rox subsystems, -v2 feature-flag isolation, workflow guards, and .sqlx caches remain intact."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = resolve_repo_root()

    def test_rox_core_subsystems_present(self) -> None:
        required_files = (
            "crates/accounts/enterprise/Cargo.toml",
            "crates/passwords/passwords/core/Cargo.toml",
            "crates/platform/auth/rox_auth/Cargo.toml",
            "crates/types/ids/rox_user_id/Cargo.toml",
            "crates/extensions/extensions/Cargo.toml",
            "crates/extensions/extension_catalog/Cargo.toml",
            "crates/extensions/extension_manifest/Cargo.toml",
            "crates/extensions/extension_packages/Cargo.toml",
            "crates/ai/teammates/roxd/Cargo.toml",
            "services/authentication_service/Cargo.toml",
            ".github/workflows/linear-release.yml",
        )
        missing = [r for r in required_files if not (self.root / r).is_file()]
        self.assertEqual(missing, [], f"Critical Rox subsystem files missing: {missing}")

        # UserProvider::Rox in email subsystem
        email_core_matches = list((self.root / "crates/email/email/core/src").rglob("*.rs"))
        self.assertTrue(
            any("Rox" in f.read_text(encoding="utf-8", errors="replace") for f in email_core_matches),
            "UserProvider::Rox missing from crates/email/email/core",
        )

        # Extensions v0.2 acting_session_id lineage in messages_core
        events_rs = (self.root / "crates/comms/messages/core/src/events.rs").read_text(encoding="utf-8")
        self.assertIn("acting_session_id", events_rs, "MessagePostedMetadata::acting_session_id missing!")

        # -v2 ProductKey feature-flag isolation
        ff_dir = self.root / "crates/platform/config/feature_flags/core/src"
        self.assertTrue(
            ff_dir.is_dir() and any("-v2" in f.read_text(encoding="utf-8", errors="replace") for f in ff_dir.rglob("*.rs")),
            "Rox -v2 feature-flag isolation missing from feature_flags_core!",
        )

    def test_upstream_deploy_workflows_stay_neutralized(self) -> None:
        sys.path.insert(0, str(self.root / "tooling" / "rox_rebrand"))
        from rules import UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS  # noqa: E402

        wf_dir = self.root / ".github" / "workflows"
        active_leaks: list[str] = []
        for wf_name in UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS:
            wf_path = wf_dir / wf_name
            if not wf_path.is_file():
                continue
            txt = wf_path.read_text(encoding="utf-8")
            m_on = re.search(
                r"(?m)^on:\s*\n((?:[ \t]+.*\n|[ \t]*\n)*)",
                txt,
            )
            on_block = m_on.group(1) if m_on else ""
            if re.search(r"(?m)^  (?:push|schedule|workflow_run):", on_block):
                active_leaks.append(wf_name)
        self.assertEqual(active_leaks, [], f"Upstream deploy workflows re-enabled auto-triggers: {active_leaks}")

    def test_sqlx_offline_query_hashes_match_contents(self) -> None:
        sqlx_dir = self.root / ".sqlx"
        if not sqlx_dir.is_dir():
            self.skipTest(".sqlx directory not present")
        mismatches: list[str] = []
        legacy_schema_tokens = (
            f"{_M}_user",
            f"{_M}_user_id",
            f"{_M}_id",
            f"body_{_M}",
            f"restore_body_{_M}",
            f"to_merge_{_M}_user_id",
            f"primary_{_M}_id",
            f"child_{_M}_id",
            f"shared_{_M}_id",
            f"{_M}_absorbed",
            f"{_MC}Prompt",
            f"{_MC}UserIdStr",
        )
        schema_leaks: list[str] = []
        for qfile in sorted(sqlx_dir.glob("query-*.json")):
            expected_hash = qfile.stem.removeprefix("query-")
            raw = qfile.read_text(encoding="utf-8")
            data = json.loads(raw)
            query = data.get("query", "")
            actual_hash = hashlib.sha256(query.encode("utf-8")).hexdigest()
            if actual_hash != expected_hash:
                mismatches.append(f"{qfile.name} != {actual_hash}")
                if len(mismatches) >= 10:
                    break
            if _M in raw.lower():
                col_names = " ".join(c.get("name", "") for c in data.get("describe", {}).get("columns", []))
                hay = f"{query}\n{col_names}"
                for tok in legacy_schema_tokens:
                    if re.search(rf"\b{re.escape(tok)}\b", hay):
                        schema_leaks.append(f"{qfile.name}:{tok}")
                        break
        self.assertEqual(mismatches, [], f".sqlx query SHA-256 hash mismatch: {mismatches}")
        self.assertEqual(schema_leaks, [], f"Legacy PostgreSQL schema identifiers leaked into .sqlx: {schema_leaks[:15]}")

    def test_sql_migrations_free_of_legacy_filenames_and_schema_identifiers(self) -> None:
        mig_dirs = (
            "crates/rox_db/rox_db_client/migrations",
            "services/ai_editing_service/migrations",
            "services/cla_service/migrations",
            "services/delete_chat_service/migrations",
            "services/document_text_extractor_service/migrations",
            "services/sync_service/database/user-peer-mapping/migrations",
        )
        bad_filenames: list[str] = []
        bad_ddl: list[str] = []
        forbidden_sql_ident_re = re.compile(
            rf"\b(?:{_M}_user(?:_[a-z0-9_]+)?|{_M}_id|{_M}_ids|{_M}_prompt(?:_[a-z0-9_]+)?|"
            rf"body_{_M}|restore_body_{_M}|to_merge_{_M}_user_id|primary_{_M}_id|child_{_M}_id|"
            rf"shared_{_M}_id|email_attachments_{_M}|attachments_{_M}|"
            rf"{_MC}Prompt(?:Permission|Attachment)?|{_MC}tation)\b"
        )
        for rel_dir in mig_dirs:
            mdir = self.root / rel_dir
            if not mdir.is_dir():
                continue
            for sf in sorted(mdir.glob("*.sql")):
                if _M in sf.name.lower():
                    bad_filenames.append(f"{rel_dir}/{sf.name}")
                no_comments = re.sub(r"--[^\n]*", "", sf.read_text(encoding="utf-8"))
                m = forbidden_sql_ident_re.search(no_comments)
                if m:
                    bad_ddl.append(f"{rel_dir}/{sf.name} -> {m.group(0)}")
        self.assertEqual(bad_filenames, [], f"Legacy brand in SQL migration filenames: {bad_filenames}")
        self.assertEqual(bad_ddl, [], f"Legacy PostgreSQL schema identifiers in SQL migrations: {bad_ddl[:20]}")


class TestRussianLocalizationIntegrity(unittest.TestCase):
    """5. Verify Russian localization completeness, placeholder validity, Cyrillic presence, and brand cleanliness."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.root = resolve_repo_root()

    def test_web_html_and_i18n_router_register_russian(self) -> None:
        index_html = (self.root / "apps/web/index.html").read_text(encoding="utf-8")
        self.assertIn('<html lang="ru">', index_html, "apps/web/index.html must default to <html lang=\"ru\">")

        i18n_ts = (self.root / "apps/web/src/lib/i18n/i18n.ts").read_text(encoding="utf-8")
        self.assertTrue(
            "import ru from './locales/ru'" in i18n_ts or "ru: () => import('./locales/ru')" in i18n_ts,
            "Russian locale import missing in i18n.ts",
        )

    def test_extensions_russian_locale_catalogs_complete_and_clean(self) -> None:
        ext_root = self.root / "extensions"
        ru_dir = ext_root / "locales" / "ru"
        self.assertTrue(ru_dir.is_dir(), "Missing extensions/locales/ru directory")

        ext_pkgs = sorted(
            d.name for d in ext_root.iterdir()
            if d.is_dir() and d.name.startswith("ext-") and (d / "extension.toml").is_file() or (d / "manifest.json").is_file()
        )
        # Also collect from ru_dir directly
        ru_files = sorted(ru_dir.glob("ext-*.json"))
        self.assertGreaterEqual(len(ru_files), 50, f"Expected >=50 Russian extension locale files, found {len(ru_files)}")

        missing_ru = [pkg for pkg in ext_pkgs if not (ru_dir / f"{pkg}.json").is_file()]
        self.assertEqual(missing_ru, [], f"Extensions missing Russian locale catalog: {missing_ru}")

        issues: list[str] = []
        for rf in ru_files:
            try:
                data = json.loads(rf.read_text(encoding="utf-8"))
            except json.JSONDecodeError as exc:
                issues.append(f"{rf.name}: invalid JSON ({exc})")
                continue
            if not isinstance(data, dict) or not data:
                issues.append(f"{rf.name}: empty catalog")
                continue
            cyrillic_values = 0
            for k, v in data.items():
                if not isinstance(v, str) or not v.strip():
                    issues.append(f"{rf.name}:{k}: empty value")
                    continue
                if CYRILLIC_RE.search(v):
                    cyrillic_values += 1
                if f"{_M}.com" in v.lower() or STANDALONE_MACRO_RE.search(v):
                    issues.append(f"{rf.name}:{k}: contains old brand in Russian text: {v!r}")
                if UNCLOSED_PLACEHOLDER_RE.search(v):
                    issues.append(f"{rf.name}:{k}: malformed placeholder in {v!r}")
            if cyrillic_values == 0:
                issues.append(f"{rf.name}: contains zero Cyrillic strings")
        self.assertEqual(issues, [], f"Russian extension locale issues: {issues[:20]}")

    def test_web_russian_dictionaries_valid_and_brand_clean(self) -> None:
        for rel, min_bytes in (
            ("apps/web/src/lib/i18n/locales/ru.ts", 120_000),
            ("apps/web/src/lib/i18n/locales/extensions/ru.ts", 150_000),
        ):
            p = self.root / rel
            self.assertTrue(p.is_file(), f"Missing Russian dictionary: {rel}")
            raw = p.read_bytes()
            self.assertGreater(len(raw), min_bytes, f"{rel} shrank unexpectedly ({len(raw)} bytes < {min_bytes})")
            txt = raw.decode("utf-8")

            # Cyrillic coverage check
            cyr_words = re.findall(r"[А-Яа-яЁё]{3,}", txt)
            self.assertGreater(len(cyr_words), 1500, f"{rel}: insufficient Russian Cyrillic words ({len(cyr_words)})")

            # Placeholder balance check (`{{name}}`)
            open_ph = len(re.findall(r"\{\{", txt))
            close_ph = len(re.findall(r"\}\}", txt))
            self.assertEqual(open_ph, close_ph, f"{rel}: unbalanced '{{{{' ({open_ph}) vs '}}}}' ({close_ph})")
            self.assertIsNone(UNCLOSED_PLACEHOLDER_RE.search(txt), f"{rel}: malformed empty/unclosed '{{{{...}}}}' placeholder")

            # Brand hygiene inside Russian UI dictionary (allow Excel/VBA spreadsheet macro references)
            bad_lines: list[str] = []
            for lineno, line in enumerate(txt.splitlines(), start=1):
                if f"{_M}.com" in line.lower() or f"{_M}.app" in line.lower():
                    bad_lines.append(f"{rel}:{lineno}: {line.strip()[:120]}")
                elif STANDALONE_MACRO_RE.search(line):
                    if not any(excel_kw in line.lower() for excel_kw in ("excel", "vba", "xlsm", "таблиц")):
                        bad_lines.append(f"{rel}:{lineno}: {line.strip()[:120]}")
            self.assertEqual(bad_lines, [], f"Old brand 'Macro' leaked into Russian UI dictionary:\n" + "\n".join(bad_lines[:15]))


SUITE_CLASSES = (
    TestBrandAndIdentifierHygiene,
    TestThirdPartyAndLegacyUrlHygiene,
    TestMediaAssetsAndLogoIntegrity,
    TestRoxPatchesAndSubsystems,
    TestRussianLocalizationIntegrity,
)


def run_integrity_suite(root: Path) -> dict[str, object]:
    """Programmatic runner returning a structured scorecard for CI, agents, and Slack reporting."""
    prev = os.environ.get("ROX_VERIFY_ROOT")
    os.environ["ROX_VERIFY_ROOT"] = str(root.resolve())
    try:
        suites_report: dict[str, dict[str, object]] = {}
        total_tests = 0
        total_failures = 0
        loader = unittest.TestLoader()
        for cls in SUITE_CLASSES:
            suite = loader.loadTestsFromTestCase(cls)
            buf = io.StringIO()
            runner = unittest.TextTestRunner(stream=buf, verbosity=2)
            res = runner.run(suite)
            fails = len(res.failures) + len(res.errors)
            total_tests += res.testsRun
            total_failures += fails
            details = [
                {"test": str(tc), "traceback": tb}
                for tc, tb in (*res.failures, *res.errors)
            ]
            suites_report[cls.__name__] = {
                "passed": fails == 0,
                "tests_run": res.testsRun,
                "failures": fails,
                "details": details,
            }
        return {
            "overall_passed": total_failures == 0,
            "total_tests": total_tests,
            "total_failures": total_failures,
            "suites": suites_report,
        }
    finally:
        if prev is None:
            os.environ.pop("ROX_VERIFY_ROOT", None)
        else:
            os.environ["ROX_VERIFY_ROOT"] = prev


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=None, help="Repository root to verify")
    parser.add_argument("--json", action="store_true", help="Output structured JSON scorecard")
    args, remaining = parser.parse_known_args(argv)

    if args.root is not None:
        os.environ["ROX_VERIFY_ROOT"] = str(args.root.resolve(strict=True))

    if args.json:
        report = run_integrity_suite(resolve_repo_root())
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0 if report["overall_passed"] else 1

    unittest.main(argv=[sys.argv[0], *remaining], verbosity=2)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

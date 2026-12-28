import hashlib
import json
import tempfile
import tomllib
import unittest
from pathlib import Path

from apply import rewrite_text_content, run_engine
import visible_name
from visible_name import rename_visible_name


class RoxRebrandTests(unittest.TestCase):
    def test_runtime_target_survives_the_asset_rebrand(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for schema in ("packages/sdk/specs/agent-harness.json", "apps/web/src/lib/service-clients/service-agent-harness/openapi.json"):
                path = root / schema
                path.parent.mkdir(parents=True)
                path.write_text('{"enum":["in-memory","macrod"],"icon":"/macro-favicon.svg"}')
                run_engine(root)
                self.assertEqual(json.loads(path.read_text()), {
                    "enum": ["in-memory", "macrod"], "icon": "/rox-mark.png"
                })

    def test_authored_postmortem_content_survives_legacy_import_cleanup(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            year = root / "postmortems/2026"
            year.mkdir(parents=True)
            authored_text = (
                '---\npr: 123\ntitle: "fix(rebrand): preserve compatibility"\n'
                'date: 2026-12-14\narea: "rebrand"\ncrates: []\n'
                'paths:\n  - "apps/web/tauri/Cargo.lock"\nseverity: ci\nsource: "written"\n---\n\n'
                '# Preserve compatibility\n\n'
                '[#123](https://github.com/id-2/0-macro/pull/123).\n\n'
                '## Symptom\n\nThe historical field was `macro_user_id`; Cargo.lock used its old package name.\n\n'
                '## Root cause\n\nThe body mentions source: backfilled; that is not its metadata.\n\n'
                '## Fix\n\nRetain the deployed claim.\n\n'
                '## How it was found\n\nA failing check.\n\n'
                '## Prevention\n\nPreserve this record byte for byte.\n\n'
                '## Prior art\n\nNone found.\n'
            )
            authored = year / "2026-12-14-pr123-authored.md"
            authored.write_text(authored_text)
            unknown = year / "unclassified.md"
            unknown_text = '# Notes\n\nsource: backfilled\nHistorical `macro_user_id` and Cargo.lock.\n'
            unknown.write_text(unknown_text)
            backfilled_text = authored_text.replace(
                'source: "written"', 'source: backfilled',
            ).replace(
                'https://github.com/id-2/0-macro/pull/123',
                'https://github.com/macro-inc/macro/pull/123',
            )
            imported = year / "2026-12-14-pr123-imported.md"
            imported.write_text(backfilled_text)
            enriched = year / "2026-12-14-pr123-enriched.md"
            enriched.write_text(backfilled_text.replace('source: backfilled\n---', 'source: enriched\n---'))
            local_import = year / "2026-12-14-pr123-local-import.md"
            local_text = backfilled_text.replace(
                'https://github.com/macro-inc/macro/pull/123',
                'https://github.com/id-2/0-macro/pull/123',
            ) + '\n[#123](https://github.com/macro-inc/macro/pull/123).\n'
            local_import.write_text(local_text)
            ambiguous = year / "2026-12-14-pr123-conflicting-links.md"
            ambiguous_text = local_text.replace(
                '[#123](https://github.com/id-2/0-macro/pull/123)',
                '[Local review #456](https://github.com/id-2/0-macro/pull/456)',
            ).replace(
                '\n## Symptom',
                '\n[#123](https://github.com/macro-inc/macro/pull/123).\n\n## Symptom',
                1,
            )
            ambiguous.write_text(ambiguous_text)
            raw_reference = year / "2026-12-14-pr123-raw-reference.md"
            raw_text = backfilled_text.replace(
                '\n## Symptom', '\nhttps://github.com/id-2/0-macro/pull/456\n\n## Symptom', 1,
            )
            raw_reference.write_text(raw_text)

            pending = run_engine(root, check_only=True)
            self.assertEqual(pending["moved_paths"], 2)
            self.assertEqual(pending["rewritten_files"], 0)
            self.assertTrue(imported.exists())
            self.assertTrue(enriched.exists())
            self.assertEqual(authored.read_bytes(), authored_text.encode())
            run_engine(root)
            self.assertFalse(imported.exists())
            self.assertFalse(enriched.exists())
            self.assertEqual(authored.read_bytes(), authored_text.encode())
            self.assertEqual(unknown.read_bytes(), unknown_text.encode())
            self.assertEqual(local_import.read_bytes(), local_text.encode())
            self.assertEqual(ambiguous.read_bytes(), ambiguous_text.encode())
            self.assertEqual(raw_reference.read_bytes(), raw_text.encode())
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_jwt_compatibility_fields_survive_without_duplicate_rox_fields(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rust_path = root / "crates/platform/auth/rox_auth/src/middleware/decode_jwt.rs"
            rust_path.parent.mkdir(parents=True)
            claims = (
                "struct RawRoxAccessToken {\n"
                "    rox_user_id: Option<String>,\n"
                "    macro_user_id: Option<String>,\n"
                "    rox_organization_id: Option<i32>,\n"
                "    macro_organization_id: Option<i32>,\n"
                "    root_rox_id: Option<String>,\n"
                "    root_macro_id: Option<String>,\n"
                "}\n"
                "let id = raw.rox_user_id.or(raw.macro_user_id);\n"
                "let org = raw.rox_organization_id.or(raw.macro_organization_id);\n"
                "let root = raw.root_rox_id.or(raw.root_macro_id);\n"
                "fn test_decode_legacy_macro_user_id_claim_alias() {}\n"
                "fn test_decode_dual_rox_and_macro_user_id_claims() {}\n"
                'let legacy = json!({"macro_user_id": "macro|legacy@example.invalid", '
                '"macro_organization_id": 42, "root_macro_id": "root-1"});\n'
                'let dual = json!({"rox_user_id": "new", "macro_user_id": "old"});\n'
            )
            rust_path.write_text("use macro_user_id::MacroUserIdStr;\n" + claims)
            lambda_path = root / "infra/stacks/fusionauth-instance/templates/populate_jwt_local.js"
            lambda_path.parent.mkdir(parents=True)
            lambda_source = (
                "function populate(jwt, user) {\n"
                "  jwt.rox_user_id = 'macro|' + user.email;\n"
                "  jwt.macro_user_id = 'macro|' + user.email;\n"
                "}\n"
            )
            lambda_path.write_text(lambda_source)
            unrelated = rust_path.parent / "other.rs"
            unrelated.write_text("struct User { macro_user_id: String }\n")

            run_engine(root)

            self.assertEqual(rust_path.read_text(), "use rox_user_id::RoxUserIdStr;\n" + claims)
            self.assertEqual(lambda_path.read_text(), lambda_source)
            self.assertEqual(unrelated.read_text(), "struct User { rox_user_id: String }\n")
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_local_lock_names_and_references_change_without_dependency_updates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lock = root / "Cargo.lock"
            original = (
                '# This file is automatically generated by Cargo.\nversion = 4\n\n'
                '[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = [\n'
                ' "macro_user_id",\n "macro_uuid 0.1.0",\n "macro_external",\n]\n\n'
                '[[package]]\nname = "macro_user_id"\nversion = "0.1.0"\ndependencies = [\n "macro_uuid",\n]\n\n'
                '[[package]]\nname = "macro_uuid"\nversion = "0.1.0"\n\n'
                '[[package]]\nname = "macro_external"\nversion = "7.2.1"\n'
                'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                'checksum = "abcdef0123456789"\n'
            )
            lock.write_text(original)
            run_engine(root)
            before = tomllib.loads(original)
            after = tomllib.loads(lock.read_text())
            self.assertEqual(after["version"], before["version"])
            self.assertEqual([p["name"] for p in after["package"]], ["app", "rox_user_id", "rox_uuid", "macro_external"])
            self.assertEqual(after["package"][0]["dependencies"], ["rox_user_id", "rox_uuid 0.1.0", "macro_external"])
            self.assertEqual(after["package"][1]["dependencies"], ["rox_uuid"])
            self.assertEqual(after["package"][3], before["package"][3])
            self.assertEqual([p["version"] for p in after["package"]], [p["version"] for p in before["package"]])
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_ambiguous_local_lock_rename_stops_without_changing_the_lock(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lock = root / "Cargo.lock"
            external = 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
            for name, source, reason in (
                ("macro_user_id", external, "shares a name with an external package"),
                ("rox_user_id", external, "target already exists"),
                ("rox_user_id", "", "target already exists"),
            ):
                with self.subTest(name=name, external=bool(source)):
                    original = (
                        'version = 4\n'
                        '[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = [\n "macro_user_id",\n]\n'
                        '[[package]]\nname = "macro_user_id"\nversion = "0.1.0"\n'
                        f'[[package]]\nname = "{name}"\nversion = "1.0.0"\n{source}'
                    )
                    lock.write_text(original)
                    with self.assertRaisesRegex(ValueError, reason):
                        run_engine(root)
                    self.assertEqual(lock.read_text(), original)

    def test_rebrand_preserves_authored_postmortems_and_only_purges_upstream_records(self):
        authored_canonical = '''---
pr: 7
source: written
---

# Fix package validation

[#7](https://github.com/id-2/0-macro/pull/7).

## Symptom

The package validation failed.

## Prior art

- [#3](https://github.com/macro-inc/macro/pull/3).
- [#4](https://github.com/macro-inc/macro/pull/4), merged 2026-12-08.
'''
        authored_prefixed = '''---
pr: 58
source: written
---

# Align trusted publishing and release reporting

[PR #58](https://github.com/id-2/0-macro/pull/58).

## Symptom

The release summary reported an unconfirmed publish.
'''
        upstream_canonical = '''---
pr: 3
source: written
---

# Earlier package validation fix

[#3](https://github.com/macro-inc/macro/pull/3).

## Symptom

An earlier package validation failed.
'''
        upstream_backfilled = '''---
pr: 4
source: backfilled
---

# Backfilled package validation fix

[#4](https://github.com/macro-inc/macro/pull/4), merged 2026-12-08.

## Symptom

A backfilled package validation failed.
'''
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            year = root / "postmortems" / "2026"
            year.mkdir(parents=True)
            current = year / "2026-12-14-pr7-package-validation.md"
            prefixed = year / "2026-12-14-pr58-sdk-publishing-guards.md"
            legacy = year / "2026-01-01-pr3-package-validation.md"
            backfilled = year / "2026-12-08-pr4-package-validation.md"
            unknown = year / "needs-review.md"
            current.write_text(authored_canonical)
            prefixed.write_text(authored_prefixed)
            legacy.write_text(upstream_canonical)
            backfilled.write_text(upstream_backfilled)
            unknown.write_text("Provenance has not been established.\n")

            self.assertEqual(run_engine(root, check_only=True)["moved_paths"], 2)
            self.assertTrue(legacy.exists())
            self.assertTrue(backfilled.exists())
            self.assertEqual(run_engine(root, check_only=False)["moved_paths"], 2)
            self.assertTrue(year.is_dir())
            self.assertFalse(legacy.exists())
            self.assertFalse(backfilled.exists())
            self.assertEqual(current.read_text(), authored_canonical)
            self.assertEqual(prefixed.read_text(), authored_prefixed)
            self.assertEqual(unknown.read_text(), "Provenance has not been established.\n")
            self.assertEqual(run_engine(root, check_only=True)["moved_paths"], 0)

    def test_cargo_lock_preserves_external_packages_and_resolves_local_edges(self):
        lock = '''# This file is automatically @generated by Cargo.
version = 4

[[package]]
name = "app"
version = "0.1.0"
dependencies = [
 "macro_bundle_updater_plugin",
 "macro_user_id 0.1.0",
 "macro_user_id 1.0.0",
 "macro_auth 0.1.0",
 "macro_auth 0.1.0 (git+https://example.com/macro_auth#abc)",
 "proc-macro2",
]

[[package]]
name = "macro_bundle_updater_plugin"
version = "0.1.0"

[[package]]
name = "macro_user_id"
version = "0.1.0"

[[package]]
name = "macro_auth"
version = "0.1.0"

[[package]]
name = "macro_user_id"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "unchanged-registry-checksum"

[[package]]
name = "macro_auth"
version = "0.1.0"
source = "git+https://example.com/macro_auth#abc"

[[package]]
name = "proc-macro2"
version = "1.0.100"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "unchanged-third-party-checksum"
'''
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            native = root / "apps" / "web" / "tauri"
            native.mkdir(parents=True)
            path = native / "Cargo.lock"
            path.write_text(lock)

            self.assertEqual(run_engine(root, check_only=True)["rewritten_files"], 1)
            self.assertEqual(path.read_text(), lock)
            self.assertEqual(run_engine(root, check_only=False)["rewritten_files"], 1)
            rewritten = path.read_text()
            packages = tomllib.loads(rewritten)["package"]
            self.assertEqual(packages[0]["dependencies"], [
                "rox_bundle_updater_plugin",
                "rox_user_id 0.1.0",
                "macro_user_id 1.0.0",
                "rox_auth 0.1.0",
                "macro_auth 0.1.0 (git+https://example.com/macro_auth#abc)",
                "proc-macro2",
            ])
            self.assertEqual(packages[1]["name"], "rox_bundle_updater_plugin")
            self.assertEqual(packages[2]["name"], "rox_user_id")
            self.assertEqual(packages[3]["name"], "rox_auth")
            self.assertEqual(packages[4:], tomllib.loads(lock)["package"][4:])
            self.assertTrue(rewritten.startswith(lock.split("[[package]]", 1)[0]))
            self.assertEqual(run_engine(root, check_only=True)["rewritten_files"], 0)
            self.assertEqual(run_engine(root, check_only=False)["rewritten_files"], 0)
            self.assertEqual(path.read_text(), rewritten)

    def test_deep_rebrand_and_idempotency(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            # 1. Crate directory + Cargo.toml
            crate_dir = root / "crates" / "platform" / "auth" / "macro_auth" / "src"
            crate_dir.mkdir(parents=True)
            (crate_dir.parent / "Cargo.toml").write_text(
                '[package]\nname = "macro_auth"\nversion = "0.1.0"\n\n'
                '[dependencies]\nmacro_user_id = { workspace = true }\nmacro_env = { path = "../../config/macro_env" }\n',
                encoding="utf-8",
            )
            # Rust source with crate path, SQL ::text cast, DB submodule path, Rust macro_rules!, and DB field
            (crate_dir / "macro_helper.rs").write_text(
                "use macro_user_id::MacroUserIdStr;\n"
                "macro_rules! check_id { ($x:expr) => { $x.macro_user_id }; }\n"
                "pub struct MacroAuthToken { pub macro_user_id: MacroUserIdStr<'static> }\n"
                'pub const Q: &str = "DELETE FROM t WHERE macro_user_id::text = $1";\n'
                "pub fn link() { macro_db_client::macro_user_links::insert_edge(); }\n",
                encoding="utf-8",
            )

            # 2. Frontend package.json + HTML title + preserved MacRoman/allowMacros
            web_dir = root / "apps" / "web"
            (web_dir / "src" / "components").mkdir(parents=True)
            (web_dir / "package.json").write_text(
                '{"name": "@macro-inc/web", "dependencies": {"@macro-inc/sdk": "workspace:*"}}\n',
                encoding="utf-8",
            )
            (web_dir / "index.html").write_text(
                "<html><head><title>Macro — Workspace</title></head></html>\n",
                encoding="utf-8",
            )
            (web_dir / "src" / "components" / "MacroLogo.tsx").write_text(
                "export const allowMacros = true;\nexport const enc = 'MacRoman';\nexport function MacroLogo() {}\n",
                encoding="utf-8",
            )

            # 3. Historical & future SQL migrations + migration filenames ARE rebranded to rox_* schema
            mig_dir = root / "crates" / "macro_db" / "macro_db_client" / "migrations"
            mig_dir.mkdir(parents=True)
            (mig_dir / "0001_baseline.sql").write_text(
                "CREATE TABLE macro_user (id uuid PRIMARY KEY, macro_id text, body_macro text);\n"
                'CREATE TABLE "MacroPrompt" (id text PRIMARY KEY, macro_prompt_id text);\n'
                "CREATE TYPE computer_timer_kind AS ENUM ('macrod_missing', 'restart_due');\n",
                encoding="utf-8",
            )
            (mig_dir / "20260528154851_macro_user_links.sql").write_text(
                "CREATE TABLE macro_user_links (primary_macro_id text, child_macro_id text, to_merge_macro_user_id uuid);\n",
                encoding="utf-8",
            )

            # 4. .sqlx query cache with MacroUserIdStr type override, SQL schema columns & body_macro
            sqlx_dir = root / ".sqlx"
            sqlx_dir.mkdir()
            orig_q = 'SELECT id AS "id: MacroUserIdStr", macro_user_id, body_macro FROM macro_user'
            orig_h = hashlib.sha256(orig_q.encode()).hexdigest()
            (sqlx_dir / f"query-{orig_h}.json").write_text(
                json.dumps({
                    "db_name": "PostgreSQL",
                    "query": orig_q,
                    "describe": {
                        "columns": [
                            {"ordinal": 0, "name": "id: MacroUserIdStr", "type_info": "Text"},
                            {"ordinal": 1, "name": "macro_user_id!", "type_info": "Uuid"},
                            {"ordinal": 2, "name": "body_macro?", "type_info": "Text"},
                        ]
                    },
                    "hash": orig_h,
                }),
                encoding="utf-8",
            )

            # 5. Upstream deploy workflow trigger neutralization + product macro.com + _macro_ module/sql renames
            wf_dir = root / ".github" / "workflows"
            wf_dir.mkdir(parents=True)
            (wf_dir / "deploy_on_push.yml").write_text(
                "name: Deploy on Push\non:\n  push:\n    branches:\n      - main\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n",
                encoding="utf-8",
            )
            (root / "README.md").write_text("Visit https://macro.com and https://docs.macro.com\n", encoding="utf-8")
            (crate_dir / "gtm_macro_staff.rs").write_text("pub struct Staff;\n", encoding="utf-8")
            (crate_dir / "linked_macro_users.sql").write_text("SELECT 1;\n", encoding="utf-8")
            (crate_dir / "lib.rs").write_text(
                'pub mod gtm_macro_staff;\nuse crate::gtm_macro_staff::Staff;\nconst Q: &str = "src/linked_macro_users.sql";\n',
                encoding="utf-8",
            )

            # First apply
            res1 = run_engine(root, check_only=False)
            self.assertGreater(res1["moved_paths"], 0)
            self.assertGreater(res1["rewritten_files"], 0)
            self.assertEqual(res1["sqlx_rehashed"], 1)

            # Verify moved crate & rewritten Cargo.toml
            new_cargo = (root / "crates" / "platform" / "auth" / "rox_auth" / "Cargo.toml").read_text()
            self.assertIn('name = "rox_auth"', new_cargo)
            self.assertIn("rox_user_id = { workspace = true }", new_cargo)
            self.assertIn('rox_env = { path = "../../config/rox_env" }', new_cargo)

            # Verify Rust + SQL schema rebrand: macro_rules! preserved, macro_user_id -> rox_user_id everywhere!
            new_rs = (root / "crates" / "platform" / "auth" / "rox_auth" / "src" / "rox_helper.rs").read_text()
            self.assertIn("use rox_user_id::RoxUserIdStr;", new_rs)
            self.assertIn("macro_rules! check_id", new_rs)
            self.assertIn("$x.rox_user_id", new_rs)
            self.assertIn("pub struct RoxAuthToken { pub rox_user_id: RoxUserIdStr<'static> }", new_rs)
            self.assertIn("WHERE rox_user_id::text = $1", new_rs)
            self.assertIn("rox_db_client::rox_user_links::insert_edge()", new_rs)

            # Verify frontend renames + MacRoman/allowMacros preservation
            self.assertIn("<title>Rox — Workspace</title>", (web_dir / "index.html").read_text())
            self.assertIn('"@rox-one/sdk"', (web_dir / "package.json").read_text())
            logo_txt = (web_dir / "src" / "components" / "RoxLogo.tsx").read_text()
            self.assertIn("allowMacros = true", logo_txt)
            self.assertIn("'MacRoman'", logo_txt)
            self.assertIn("function RoxLogo()", logo_txt)

            # Verify SQL migrations & migration filenames rebranded to rox_* while preserving historical 'macrod_missing' enum literal
            baseline_sql = (root / "crates" / "rox_db" / "rox_db_client" / "migrations" / "0001_baseline.sql").read_text()
            self.assertIn("CREATE TABLE rox_user (id uuid PRIMARY KEY, rox_id text, body_rox text);", baseline_sql)
            self.assertIn('CREATE TABLE "RoxPrompt" (id text PRIMARY KEY, rox_prompt_id text);', baseline_sql)
            self.assertIn("'macrod_missing'", baseline_sql)

            renamed_mig = root / "crates" / "rox_db" / "rox_db_client" / "migrations" / "20260528154851_rox_user_links.sql"
            self.assertTrue(renamed_mig.is_file())
            self.assertFalse((root / "crates" / "rox_db" / "rox_db_client" / "migrations" / "20260528154851_macro_user_links.sql").exists())
            self.assertIn(
                "CREATE TABLE rox_user_links (primary_rox_id text, child_rox_id text, to_merge_rox_user_id uuid);",
                renamed_mig.read_text(),
            )

            # Verify .sqlx rehash & column descriptor update
            exp_q = 'SELECT id AS "id: RoxUserIdStr", rox_user_id, body_rox FROM rox_user'
            exp_h = hashlib.sha256(exp_q.encode()).hexdigest()
            sqlx_out = sqlx_dir / f"query-{exp_h}.json"
            self.assertTrue(sqlx_out.is_file())
            self.assertFalse((sqlx_dir / f"query-{orig_h}.json").exists())
            sqlx_data = json.loads(sqlx_out.read_text())
            self.assertEqual(
                [c["name"] for c in sqlx_data["describe"]["columns"]],
                ["id: RoxUserIdStr", "rox_user_id!", "body_rox?"],
            )

            # Verify workflow trigger neutralized + product macro.com + _macro_ module/sql renames
            wf_txt = (wf_dir / "deploy_on_push.yml").read_text()
            self.assertIn("workflow_dispatch: {}", wf_txt)
            self.assertNotIn("branches:", wf_txt)
            self.assertEqual(
                (root / "README.md").read_text(),
                "Visit https://rox.one and https://docs.rox.one\n",
            )
            new_lib_rs = (root / "crates" / "platform" / "auth" / "rox_auth" / "src" / "lib.rs").read_text()
            self.assertIn("pub mod gtm_rox_staff;", new_lib_rs)
            self.assertIn("use crate::gtm_rox_staff::Staff;", new_lib_rs)
            self.assertIn('"src/linked_rox_users.sql"', new_lib_rs)

            # Second pass (--check) MUST be 100% idempotent (0 changes)
            res2 = run_engine(root, check_only=True)
            self.assertEqual(sum(res2.values()), 0, f"Expected idempotent second pass, got {res2}")

    def test_names_written_inside_patterns_are_renamed(self):
        cases = {
            r"/^https:\/\/docs\.macro\.com(?:\/|$)/": r"/^https:\/\/docs\.rox\.one(?:\/|$)/",
            r'IsMatch(host, "(^|\\.)macro\\.com$")': r'IsMatch(host, "(^|\\.)rox\\.one$")',
            r"/@macro-inc\/muppet\/utilities\b/": r"/@rox-one\/muppet\/utilities\b/",
            "$1/node_modules/@macro-inc\"": "$1/node_modules/@rox-one\"",
            "join(modules, '@macro-inc', 'teammate')": "join(modules, '@rox-one', 'teammate')",
            # Other people's names, and words that only start alike.
            r"grep 'macro-inc\.cachix\.org'": r"grep 'macro-inc\.cachix\.org'",
            "github.com/macro-inc/macro": "github.com/macro-inc/macro",
            "@macro-incubator/x": "@macro-incubator/x",
            r"macro\.commit": r"macro\.commit",
        }
        for before, after in cases.items():
            with self.subTest(before):
                renamed = rewrite_text_content("packages/example/pattern.txt", before)
                self.assertEqual(renamed, after)
                self.assertEqual(rewrite_text_content("packages/example/pattern.txt", renamed), after)

    def test_scripts_without_an_extension_and_lockfiles_follow_the_packages(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            files = {
                "nix/files/start-agent": (
                    "tool=$runtime/node_modules/@macro-inc/teammate/patches.ts # macro_state\n",
                    "tool=$runtime/node_modules/@rox-one/teammate/patches.ts # macro_state\n",
                ),
                "docker/service.Dockerfile": (
                    "RUN mkdir -p node_modules/@macro-inc\n", "RUN mkdir -p node_modules/@rox-one\n",
                ),
                "packages/teammate/bun.lock": (
                    '"name": "@macro-inc/teammate",\n', '"name": "@rox-one/teammate",\n',
                ),
                "crates/x/fixtures/real/search.sse": (
                    "data: @macro-inc/teammate\n", "data: @macro-inc/teammate\n",
                ),
            }
            for rel, (before, _) in files.items():
                path = root / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(before, encoding="utf-8")
            run_engine(root, check_only=False)
            for rel, (_, after) in files.items():
                with self.subTest(rel):
                    self.assertEqual((root / rel).read_text(encoding="utf-8"), after)
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_the_computer_program_is_called_roxd(self):
        rel = "crates/ai/roxd/install/install.sh"
        for before, after in (
            ('"$install_dir/macrod" setup-mcp', '"$install_dir/roxd" setup-mcp'),
            ("macrod.exe", "roxd.exe"),
            ("binaries/macrod", "binaries/roxd"),
            ("run `macrod service-unit install`", "run `roxd service-unit install`"),
            ("macrod --version", "roxd --version"),
            # Installed copies look for these, so they keep their names.
            ("~/.macrod/macrod.toml", "~/.macrod/macrod.toml"),
            ("macrod-install.sh", "macrod-install.sh"),
            ("macrod-core.exe", "macrod-core.exe"),
            ("macrod.service", "macrod.service"),
            ("com.macro.macrod", "com.macro.macrod"),
        ):
            with self.subTest(before):
                self.assertEqual(visible_name.rename_program(rel, before), after)
        self.assertEqual(
            visible_name.rename_program("docs/plans/old.md", "macrod.exe"), "macrod.exe"
        )

    def test_the_harness_value_the_service_accepts_stays(self):
        text = '"enum": ["in-memory", "cursor", "macrod"]'
        for rel in (
            "apps/web/src/lib/service-clients/service-agent-harness/openapi.json",
            "packages/sdk/specs/agent-harness.json",
        ):
            with self.subTest(rel):
                self.assertEqual(rewrite_text_content(rel, text), text)

    def test_older_installed_programs_are_still_recognized(self):
        text = '"roxd" | "macrod" => Self::Macrod,'
        rel = "crates/ai/sessions/agent_harness/core/src/telemetry.rs"
        self.assertEqual(rewrite_text_content(rel, text), text)

    def test_older_session_links_keep_the_former_domain(self):
        text = r"/https:\/\/(?:[\w-]+\.)?(?:rox\.one|macro\.com)\/app\/agent/"
        self.assertEqual(rewrite_text_content("apps/web/src/features/block-pr/data/pr-origin.ts", text), text)

    def test_tree_sitter_node_kinds_in_lint_rules_are_not_renamed(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rule = root / "rules" / "ast-grep" / "example.yml"
            rule.parent.mkdir(parents=True)
            text = (
                "rule:\n  any:\n    - kind: macro_invocation\n"
                "    - kind: macro_definition\n    - kind: macro_rule\n"
            )
            rule.write_text(text, encoding="utf-8")

            run_engine(root, check_only=False)

            self.assertEqual(rule.read_text(encoding="utf-8"), text)

    def test_deploy_sync_keeps_call_contracts_but_requires_manual_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workflows = root / ".github" / "workflows"
            workflows.mkdir(parents=True)
            worker = workflows / "deploy_ai_editing_worker.yml"
            contract = (
                "  workflow_call:\n"
                "    inputs:\n"
                "      environment:\n"
                "        required: true\n"
                "        type: string\n"
                "    secrets:\n"
                "      CLOUDFLARE_API_TOKEN:\n"
                "        required: true\n"
                "  workflow_dispatch:\n"
                "    inputs:\n"
                "      environment:\n"
                "        type: choice\n"
                "        options: [dev, prod]\n"
            )
            jobs = "jobs:\n  deploy:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo deploy\n"
            worker.write_text("on:\n  push:\n" + contract + "  schedule:\n    - cron: '0 1 * * *'\n" + jobs)
            release = workflows / "release-production.yml"
            release.write_text(
                "on:\n  release:\n    types: [released]\n"
                "jobs:\n  deploy:\n    if: github.event_name == 'release'\n"
                "    uses: ./.github/workflows/deploy_ai_editing_worker.yml\n"
                "    with:\n      environment: prod\n    secrets: inherit\n"
            )

            run_engine(root)
            self.assertEqual(worker.read_text(), "on:\n" + contract + "\n" + jobs)
            events, release_jobs = release.read_text().split("jobs:\n")
            self.assertIn("workflow_dispatch:", events)
            self.assertIn("release_tag:", events)
            self.assertNotIn("  release:", events)
            self.assertNotIn("workflow_call:", events)
            self.assertIn("github.ref_type == 'tag' && inputs.release_tag == github.ref_name", release_jobs)
            self.assertNotIn("github.event_name == 'release'", release_jobs)
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_disabled_workflow_keeps_manual_dispatch_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workflows = root / ".github" / "workflows"
            workflows.mkdir(parents=True)
            wf = workflows / "email_e2e.yml"
            dispatch = (
                "  workflow_dispatch:\n"
                "    inputs:\n"
                "      known_bugs:\n"
                "        required: false\n"
                "        type: boolean\n"
            )
            jobs = "jobs:\n  e2e:\n    if: inputs.known_bugs == true\n    runs-on: ubuntu-latest\n"
            wf.write_text("on:\n  schedule:\n    - cron: '0 1 * * *'\n" + dispatch + "  pull_request: {}\n" + jobs)

            run_engine(root)

            self.assertEqual(wf.read_text(), "on:\n" + dispatch + "\n" + jobs)
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_unreviewed_caller_cannot_automate_a_reusable_deploy(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workflows = root / ".github" / "workflows"
            workflows.mkdir(parents=True)
            (workflows / "new-deploy.yml").write_text(
                "on: [push]\njobs:\n  deploy:\n"
                "    uses: './.github/workflows/deploy_all_services.yml'\n"
                "    with:\n      environment: prod\n    secrets: inherit\n"
            )
            with self.assertRaisesRegex(ValueError, "new-deploy.yml"):
                run_engine(root, check_only=True)

    def test_missing_reusable_deploy_contract_stops_sync(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            workflows = root / ".github" / "workflows"
            workflows.mkdir(parents=True)
            (workflows / "deploy_web_app.yml").write_text("on:\n  workflow_dispatch: {}\njobs: {}\n")
            with self.assertRaisesRegex(ValueError, "deploy_web_app.yml"):
                run_engine(root)

    def test_the_name_people_read_is_renamed(self):
        web = "apps/web/src/lib/core/x.ts"
        for rel, before, after in (
            (web, "return `${PREFIX}Macro - ${title}`;", "return `${PREFIX}Rox - ${title}`;"),
            (web, "title: 'Remove the Macro signature',", "title: 'Remove the Rox signature',"),
            (web, '"Macro\u2019s billing provider"', '"Rox\u2019s billing provider"'),
            ("apps/web/src/lib/i18n/locales/ja.ts", "a: '\u304cMacro\u306b\u623b\u308b',", "a: '\u304cRox\u306b\u623b\u308b',"),
            ("apps/web/src/x.tsx", "  Macro is better on desktop.", "  Rox is better on desktop."),
            ("apps/web/src/features/theme/themes/rox-dark.ts", "  name: 'Macro Dark',", "  name: 'Rox Dark',"),
            ("apps/web/tauri/p/Calls.kt", 'label("Incoming Macro call")', 'label("Incoming Rox call")'),
            ("apps/web/tauri/res/values/strings.xml", '<string name="app_name">Macro</string>', '<string name="app_name">Rox</string>'),
            (web, "'Ask @Macro to do it'", "'Ask @Rox to do it'"),
            ("apps/web/tauri/src-tauri/gen/apple/ShareExtension/Info.plist", "<string>Share to Macro</string>", "<string>Share to Rox</string>"),
            ("crates/email/invite_email/templates/invite.html", "<title>You're invited to Macro</title>", "<title>You're invited to Rox</title>"),
            ("crates/ai/sessions/agent_prompts/src/about.rs", "## What Macro is", "## What Rox is"),
            ("crates/ai/sessions/agent_prompts/src/delegating.md", "- **Macro** items", "- **Rox** items"),
        ):
            with self.subTest(before):
                self.assertEqual(rewrite_text_content(rel, before), after)

    def test_the_name_stays_where_it_is_data(self):
        web = "apps/web/src/lib/core/x.ts"
        for rel, text in (
            (web, "  // Macro opens the link."),
            (web, "function open(client: Macro<Opts>) {"),
            (web, "import { type Macro } from '@rox-one/sdk';\nfunction open(client: Macro) {"),
            ("crates/ai/sessions/agent_egress/core/src/service.rs", "McpDestination::Macro | McpDestination::Preview => {"),
            ("crates/ai/sessions/agent_prompts/AGENTS.md", "What Macro's agents are told."),
            ("crates/calendar/calendar_events/core/src/meeting_links.rs", 'const OLDER_JOIN_LINE_LABEL: &str = "Join Macro call";'),
            (web, "headers: { 'X-Macro-Passwords': '1' },"),
            (web, "const rox = new Macro({});"),
            (web, "applyTheme('Macro Light');"),
            ("apps/web/src/features/theme/themes/rox-dark.ts", "  id: 'Macro Dark',"),
            (web, "startsWith('Macro Support x ')"),
            ("apps/web/src/features/calendar/utils/macro-call-link.ts", "text === 'Join Macro call' ||"),
            ("apps/web/tauri/src-tauri/src/desktop/roxd.rs", '.map(|home| home.join("Macro"))'),
            ("apps/docs/changelog/x.mdx", "Update Macro Dark"),
        ):
            with self.subTest(text):
                self.assertEqual(rewrite_text_content(rel, text), text)

    def test_zero_macro_com_email_and_domain_rewrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            svc = root / "services" / "auth" / "src"
            svc.mkdir(parents=True)
            (svc / "lib.rs").write_text(
                'const FROM: &str = "auth@macro.com";\n'
                'const UPPER: &str = "ADMIN@MACRO.COM";\n'
                'const ENCODED: &str = "macro%7Cteo%40macro.com";\n'
                'const SPOOF: &str = "foo@notmacro.com";\n'
                'const EVIL: &str = "https://evilmacro.com/app";\n'
                'const LABEL: &str = "macro.computer_id";\n',
                encoding="utf-8",
            )
            snap_dir = root / "crates" / "replay" / "snapshots"
            snap_dir.mkdir(parents=True)
            (snap_dir / "fixture.sse").write_text('{"email":"support@macro.com"}\n', encoding="utf-8")
            (snap_dir / "fixture.sse.snap").write_text('---\nsource: test.rs\n---\n{"email":"support@macro.com"}\n', encoding="utf-8")
            svg_dir = root / "apps" / "marketing" / "src"
            svg_dir.mkdir(parents=True)
            (svg_dir / "demo.svg").write_text('<svg><text>ada@macro.com</text></svg>\n', encoding="utf-8")

            sqlx_dir = root / ".sqlx"
            sqlx_dir.mkdir()
            orig_q = "SELECT id FROM email_links WHERE rox_id NOT LIKE '%@macro.com'"
            orig_h = hashlib.sha256(orig_q.encode()).hexdigest()
            (sqlx_dir / f"query-{orig_h}.json").write_text(
                json.dumps({"db_name": "PostgreSQL", "query": orig_q, "describe": {"columns": []}, "hash": orig_h}),
                encoding="utf-8",
            )

            run_engine(root, check_only=False)

            rs_txt = (svc / "lib.rs").read_text(encoding="utf-8")
            self.assertIn('"auth@rox.one"', rs_txt)
            self.assertIn('"ADMIN@ROX.ONE"', rs_txt)
            self.assertIn('"macro%7Cteo%40rox.one"', rs_txt)
            self.assertIn('"foo@notmacro.com"', rs_txt)
            self.assertIn('"https://evilmacro.com/app"', rs_txt)
            self.assertIn('"macro.computer_id"', rs_txt)
            self.assertIn("support@rox.one", (snap_dir / "fixture.sse").read_text(encoding="utf-8"))
            self.assertIn("support@rox.one", (snap_dir / "fixture.sse.snap").read_text(encoding="utf-8"))
            self.assertIn("ada@rox.one", (svg_dir / "demo.svg").read_text(encoding="utf-8"))

            exp_q = "SELECT id FROM email_links WHERE rox_id NOT LIKE '%@rox.one'"
            exp_h = hashlib.sha256(exp_q.encode()).hexdigest()
            self.assertTrue((sqlx_dir / f"query-{exp_h}.json").is_file())
            self.assertEqual(sum(run_engine(root, check_only=True).values()), 0)

    def test_visible_name_in_programs_changes_only_string_literals(self):
        rust = (
            '// Macro owns this.\n'
            'const LOST: &str = "Macro cannot read this";\n'
            'let raw = r#"{"text":"Macro is thinking"}"#;\n'
            'let client = Macro::new();\n'
            'let sql = "SELECT id FROM t WHERE name = \'Macro\'";\n'
            'let ns = "Macro/Email";\n'
        )
        self.assertEqual(
            rename_visible_name("crates/ai/example/core/src/lib.rs", rust),
            rust.replace('"Macro cannot', '"Rox cannot').replace('"text":"Macro', '"text":"Rox'),
        )

    def test_visible_name_keeps_the_sdk_class_and_names_looked_up_later(self):
        for text in (
            "const hint = 'import { Macro } from \"@rox-one/sdk\"';\n",
            "const folder = 'Macro Archive';\n",
            "const channel = 'Macro Support x someone';\n",
        ):
            self.assertEqual(rename_visible_name("services/example/src/a.ts", text), text)

    def test_visible_name_changes_prompts_and_leaves_developer_documents(self):
        text = "Use the real Macro SDK: import {Macro} from sdk.\n"
        self.assertEqual(
            rename_visible_name("crates/ai/example/src/prompt.md", text),
            "Use the real Rox SDK: import {Macro} from sdk.\n",
        )
        self.assertEqual(rename_visible_name("crates/ai/example/SPEC.md", text), text)

if __name__ == "__main__":
    unittest.main()

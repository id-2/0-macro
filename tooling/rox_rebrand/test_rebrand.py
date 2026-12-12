import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from apply import run_engine


class RoxRebrandTests(unittest.TestCase):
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


if __name__ == "__main__":
    unittest.main()

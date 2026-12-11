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

            # 3. Historical SQL migration must stay byte-for-byte untouched
            mig_dir = root / "crates" / "macro_db" / "macro_db_client" / "migrations"
            mig_dir.mkdir(parents=True)
            mig_bytes = b"CREATE TABLE macro_user (id uuid PRIMARY KEY, macro_id text);\n"
            (mig_dir / "0001_baseline.sql").write_bytes(mig_bytes)

            # 4. .sqlx query cache with MacroUserIdStr type override
            sqlx_dir = root / ".sqlx"
            sqlx_dir.mkdir()
            orig_q = 'SELECT id AS "id: MacroUserIdStr", macro_user_id FROM "User"'
            orig_h = hashlib.sha256(orig_q.encode()).hexdigest()
            (sqlx_dir / f"query-{orig_h}.json").write_text(
                json.dumps({
                    "db_name": "PostgreSQL",
                    "query": orig_q,
                    "describe": {"columns": [{"ordinal": 0, "name": "id: MacroUserIdStr", "type_info": "Text"}]},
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

            # Verify Rust disambiguation: crate & PascalType renamed, SQL ::text cast & macro_rules! & .macro_user_id field preserved!
            new_rs = (root / "crates" / "platform" / "auth" / "rox_auth" / "src" / "rox_helper.rs").read_text()
            self.assertIn("use rox_user_id::RoxUserIdStr;", new_rs)
            self.assertIn("macro_rules! check_id", new_rs)
            self.assertIn("$x.macro_user_id", new_rs)
            self.assertIn("pub struct RoxAuthToken { pub macro_user_id: RoxUserIdStr<'static> }", new_rs)
            self.assertIn("WHERE macro_user_id::text = $1", new_rs)
            self.assertIn("rox_db_client::rox_user_links::insert_edge()", new_rs)

            # Verify frontend renames + MacRoman/allowMacros preservation
            self.assertIn("<title>Rox — Workspace</title>", (web_dir / "index.html").read_text())
            self.assertIn('"@rox-one/sdk"', (web_dir / "package.json").read_text())
            logo_txt = (web_dir / "src" / "components" / "RoxLogo.tsx").read_text()
            self.assertIn("allowMacros = true", logo_txt)
            self.assertIn("'MacRoman'", logo_txt)
            self.assertIn("function RoxLogo()", logo_txt)

            # Verify SQL migration byte-for-byte untouched inside renamed crates/rox_db/rox_db_client/migrations
            self.assertEqual(
                (root / "crates" / "rox_db" / "rox_db_client" / "migrations" / "0001_baseline.sql").read_bytes(),
                mig_bytes,
            )

            # Verify .sqlx rehash
            exp_q = 'SELECT id AS "id: RoxUserIdStr", macro_user_id FROM "User"'
            exp_h = hashlib.sha256(exp_q.encode()).hexdigest()
            self.assertTrue((sqlx_dir / f"query-{exp_h}.json").is_file())
            self.assertFalse((sqlx_dir / f"query-{orig_h}.json").exists())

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


if __name__ == "__main__":
    unittest.main()

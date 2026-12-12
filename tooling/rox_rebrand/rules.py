"""Declarative rules for the deterministic Rox deep-rebrand and downstream patch engine."""

from __future__ import annotations
import re

# Directories never traversed or modified by the rebrand engine.
SKIP_DIRS: frozenset[str] = frozenset({
    ".git",
    "node_modules",
    "target",
    "vendor",
    "dist",
    "dist-npm",
    "__pycache__",
})

# Path prefixes never rewritten by the generic text codemod.
PROTECTED_PATH_PREFIXES: tuple[str, ...] = (
    "LICENSE",
    "apps/web/LICENSE",
    "checks/checks/python/macro_email_domain.py",
    "checks/checks/python/rox_email_domain.py",
    "checks/tests/test_macro_email_domain.py",
    "checks/tests/test_rox_email_domain.py",
    "tooling/rox_rebrand/",
    "tooling/rox_sync/",
    "tooling/rox_verify/",
    "tooling/scripts/crate_moves/",
    "scripts/check-old-brand.sh",
    "docs/old-brand-allowlist.md",
    "docs/rebrand-migration.md",
)

# Legacy upstream directories and brand media assets that must be purged in Rox.
LEGACY_PURGE_PATHS: tuple[str, ...] = (
    "apps/web/public/macro-favicon.svg",
    "apps/web/public/dev/macro-favicon.svg",
    "apps/web/public/local/macro-favicon.svg",
    "apps/web/public/macro-email-logo.png",
    "apps/web/public/macro-email-icon.png",
    "apps/web/public/macro-logo-orange.png",
    "apps/marketing/public/macro-favicon.svg",
)

# Exact npm scope and package renames.
NPM_EXACT_RENAMES: tuple[tuple[str, str], ...] = (
    ("@macro-inc/macro", "@rox-one/rox"),
    ("@macro/docs", "@rox-one/docs"),
)
NPM_SCOPE_FROM = "@macro-inc/"
NPM_SCOPE_TO = "@rox-one/"

# Rust language keywords, third-party crate names, character encodings, spreadsheet
# macro domain terms, and historical rollout enum/trigger string literals that must NEVER
# be rewritten so Rust macros, Excel/VBA macro support, and forward SQL migrations work.
PRESERVED_IDENTIFIERS: frozenset[str] = frozenset({
    # Rust language & ecosystem macro identifiers + all external Cargo.lock *macro* crates
    "macro",
    "macros",
    "macro2",
    "macro_rules",
    "MACRO_RULES",
    "macro_export",
    "macro_use",
    "decl_macro",
    "macro_metavar_expr",
    "proc_macro",
    "proc_macro2",
    "proc_macro2_diagnostics",
    "proc_macro_derive",
    "proc_macro_attribute",
    "proc_macro_error",
    "proc_macro_error2",
    "proc_macro_error_attr2",
    "proc_macro_crate",
    "proc_macro_hack",
    "arg_enum_proc_macro",
    "aristo_macros",
    "async_openai_macros",
    "aws_smithy_runtime_api_macros",
    "axum_macros",
    "cached_proc_macro",
    "cached_proc_macro_types",
    "cssparser_macros",
    "darling_macro",
    "derive_builder_macro",
    "doppleganger_macros",
    "doppleganger_macros_parse",
    "equator_macro",
    "futures_macro",
    "include_dir_macros",
    "jni_macros",
    "jni_sys_macros",
    "kinded_macros",
    "lazy_regex_proc_macros",
    "maud_macros",
    "noop_proc_macro",
    "nutype_macros",
    "openssl_macros",
    "paste_macro",
    "phf_macros",
    "profiling_procmacros",
    "rmcp_macros",
    "rusticata_macros",
    "serde_with_macros",
    "specta_macros",
    "sqlx_macros",
    "sqlx_macros_core",
    "strum_macros",
    "time_macros",
    "tinyvec_macros",
    "tokio_macros",
    "tracing_macros",
    "turso_macros",
    "unused_macros",
    "wasm_bindgen_macro",
    "wasm_bindgen_macro_support",
    "wasm_bindgen_test_macro",
    "wit_bindgen_rust_macro",
    "worker_macros",
    # Character encodings & Excel/VBA spreadsheet macro domain terms
    "MacRoman",
    "Macrossa",
    "allowMacros",
    "macrosheets",
    "macro_sheet",
    "macro_sheets",
    "MACRO_SHEET",
    "MACRO_SHEET_WARNING",
    "CH_MACRO",
    "has_macros",
    "vba_macro",
    "vba_macros",
    "macro_quote",
    "TAG_MACRO_QUOTE",
    # Historical rollout enum/JSON string literals & MicroVM module name
    "macrod_missing",
    "macrod_connected",
    "macrod_misses",
    "restart_macrod",
    "test_macro_box_vm",
})

# Workspace crate base-names whose package name and directory rename from macro_* -> rox_*
# Note: `macro_user_id` crate name IS renamed to `rox_user_id` in Cargo manifests and
# Rust `use`/`rox_user_id::` paths, while physical struct field / SQL column `macro_user_id`
# is handled contextually so Cargo dependencies and SQLx queries both compile!
RENAMED_CRATE_BASES: frozenset[str] = frozenset({
    "macro_auth",
    "macro_authorization",
    "macro_authorization_core",
    "macro_authorization_inbound",
    "macro_authorization_outbound",
    "macro_aws_config",
    "macro_axum_utils",
    "macro_bundle_updater_plugin",
    "macro_cache_client",
    "macro_config",
    "macro_config_derive",
    "macro_cors",
    "macro_db_client",
    "macro_db_migrator",
    "macro_entrypoint",
    "macro_env",
    "macro_env_var",
    "macro_event_broker",
    "macro_event_broker_core",
    "macro_event_broker_inbound",
    "macro_event_broker_outbound",
    "macro_event_topics",
    "macro_kms",
    "macro_middleware",
    "macro_queues",
    "macro_redis",
    "macro_rpc",
    "macro_rpc_build",
    "macro_service_urls",
    "macro_sha_count_client",
    "macro_sync_service_jwt",
    "macro_tower_layers",
    "macro_user_id",
    "macro_uuid",
    "macrod",
})

# Explicit file/directory path component renames (applied only outside protected paths & migrations).
EXPLICIT_FILE_RENAMES: dict[str, str] = {
    "apps/web/src/components/icon/macro-logo-badge.svg": "apps/web/src/components/icon/rox-logo-badge.svg",
    "apps/web/tauri/src-tauri/icons/macos/Macro.icns": "apps/web/tauri/src-tauri/icons/macos/Rox.icns",
    "apps/web/tauri/android_push_plugin/android/src/main/res/drawable/ic_macro_notification.xml":
        "apps/web/tauri/android_push_plugin/android/src/main/res/drawable/ic_rox_notification.xml",
    "checks/checks/python/macro_email_domain.py": "checks/checks/python/rox_email_domain.py",
    "checks/tests/test_macro_email_domain.py": "checks/tests/test_rox_email_domain.py",
    "crates/email/invite_email/templates/colleague_joined_macro.html":
        "crates/email/invite_email/templates/colleague_joined_rox.html",
}

# Third-party Macro Inc. analytics / advertising tracker IDs that must never ship in Rox builds.
FORBIDDEN_THIRD_PARTY_TRACKER_IDS: tuple[str, ...] = (
    "G-52HPEL3FTV",
    "AW-11035820781",
    "GTM-M58X7PJ8",
    "639142540393286",
    "lCHSCIntvaccEO2FpY4p",
    "Gk2rCI7svaccEO2FpY4p",
)

# Only these manual entry points may call the reusable upstream deployments.
UPSTREAM_DEPLOY_CALLERS = frozenset({"deploy_on_push.yml", "release-production.yml"})
UPSTREAM_REUSABLE_DEPLOYS = frozenset({
    "deploy_all_services.yml",
    "deploy_web_app.yml",
    "deploy_website.yml",
    "deploy_sync_service.yml",
    "deploy_mcp_chatgpt_worker.yml",
    "deploy_ai_editing_worker.yml",
    "deploy_transcription_agent.yml",
})

UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS = UPSTREAM_DEPLOY_CALLERS | UPSTREAM_REUSABLE_DEPLOYS | frozenset({
    "deploy_cla_worker.yml",
    "deploy_fusionauth_instance.yml",
    "deploy_sdk_docs.yml",
    "deploy-analytics-proxy-dev.yml",
    "deploy-observability.yml",
    "deploy-pulumi-stack.yml",
    "deploy-service-generic.yml",
    "android-release-watch.yml",
    "android-release-drift.yml",
    "ios-release-watch.yml",
    "ios-release-drift.yml",
    "push_local_stack_binaries.yml",
    "cancel_stuck_cloud_storage_deploys.yml",
    "export-ci-telemetry.yml",
    "export-datadog-observability.yml",
    "email_e2e.yml",
    "email_e2e_browser.yml",
    "email_e2e_full_stack.yml",
    "cargo_deny_advisories.yml",
    "ensure_daytona_snapshot.yml",
})


def map_crate_name(name: str) -> str:
    """Map an upstream crate/package identifier to its Rox name."""
    if name == "macrod":
        return "roxd"
    if name == "macro-desktop-cef":
        return "rox-desktop-cef"
    if name in RENAMED_CRATE_BASES and name.startswith("macro_"):
        return "rox_" + name[len("macro_"):]
    if name.startswith("macro_"):
        # Catch newly added upstream `crates/**/macro_*` packages automatically
        if name not in PRESERVED_IDENTIFIERS:
            return "rox_" + name[len("macro_"):]
    return name


IDENTIFIER_TOKEN_RE = re.compile(
    r"\b(?:"
    r"macro_[A-Za-z0-9_]+"
    r"|Macro[A-Z][A-Za-z0-9_]*"
    r"|Macrotation[A-Za-z0-9_]*"
    r"|MACRO_[A-Z0-9_]+"
    r"|tryMacro[A-Z][A-Za-z0-9_]*"
    r"|hideIncompleteMacro[A-Za-z0-9_]*"
    r"|[A-Za-z0-9_]*_macro_(?:user|users|id|ids|prompt|prompts|db|email|items|message|share)[A-Za-z0-9_]*"
    r"|(?:[A-Za-z0-9_]*_)?(?:body_macro|email_attachments_macro|attachments_macro|shared_macro2?|macrodb)(?:_[A-Za-z0-9_]+)?"
    r"|macro(?:Id|Ids|IdToEmail|UserId|UserIds|UserIdStr|User|Users|Absorbed|Uuid|TaskId|Prompt|Prompts|PromptId|Call|Draft)"
    r"|(?:primary|child|shared|root|emailTo|is)MacroId"
    r"|toMergeMacroUserId|linkedMacroUsers|bodyMacro|restoreBodyMacro"
    r")\b"
)


def transform_identifier_token(token: str) -> str:
    """Deterministically transform a matched code or SQL schema identifier token if not preserved."""
    if token in PRESERVED_IDENTIFIERS:
        return token
    if token.endswith(("_proc_macro", "_proc_macros", "_procmacros")):
        return token
    if token in RENAMED_CRATE_BASES and "_" not in token[6:]:
        return map_crate_name(token)
    out = token
    if out == "macrodb":
        return "roxdb"
    if out.startswith("macro_"):
        out = "rox_" + out[6:]
    elif out.startswith("Macrotation"):
        out = "Roxtation" + out[11:]
    elif out.startswith("Macro"):
        out = "Rox" + out[5:]
    elif out.startswith("MACRO_"):
        out = "ROX_" + out[6:]
    elif out.startswith("tryMacro"):
        out = "tryRox" + out[8:]
    elif out.startswith("hideIncompleteMacro"):
        out = "hideIncompleteRox" + out[19:]
    elif out.startswith("macro") and len(out) > 5 and out[5].isupper():
        out = "rox" + out[5:]

    out = out.replace("_macrodb", "_roxdb")
    while "_macro_" in out:
        out = out.replace("_macro_", "_rox_")
    if out.endswith("_macro"):
        out = out[:-6] + "_rox"
    elif out.endswith("_macro2"):
        out = out[:-7] + "_rox2"
    out = (
        out.replace("MacroId", "RoxId")
        .replace("MacroUser", "RoxUser")
        .replace("BodyMacro", "BodyRox")
        .replace("bodyMacro", "bodyRox")
    )
    return out

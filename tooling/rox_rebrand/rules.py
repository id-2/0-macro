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

# Rust language keywords, third-party crate names, encoding/spreadsheet terms,
# and physical PostgreSQL schema column/table identifiers that must NEVER be
# rewritten so Rust macros, Excel macro support, and SQLx/live DB queries compile.
PRESERVED_IDENTIFIERS: frozenset[str] = frozenset({
    # Rust language & ecosystem macro identifiers
    "macro",
    "macros",
    "macro2",
    "macro_rules",
    "macro_export",
    "macro_use",
    "decl_macro",
    "macro_metavar_expr",
    "proc_macro",
    "proc_macro2",
    "proc_macro_derive",
    "proc_macro_attribute",
    "proc_macro_error",
    "proc_macro_error2",
    "proc_macro_crate",
    "proc_macro_hack",
    "strum_macros",
    "phf_macros",
    "unused_macros",
    "tokio_macros",
    "axum_macros",
    "sqlx_macros",
    "darling_macro",
    "paste_macro",
    "tracing_macros",
    # Character encodings & Excel/VBA spreadsheet macro domain terms
    "MacRoman",
    "allowMacros",
    "macrosheets",
    "macro_sheet",
    "macro_sheets",
    "MACRO_SHEET_WARNING",
    "CH_MACRO",
    "has_macros",
    "vba_macro",
    "vba_macros",
    # Physical PostgreSQL schema table & column identifiers (SQLx & live DB compatibility)
    "macrodb",
    "setup_macrodb",
    "macro_user",
    "macro_user_email_verification",
    "macro_user_info",
    "macro_user_links",
    "macro_user_voice",
    "team_joined_macro_email",
    "macro_user_id",
    "to_merge_macro_user_id",
    "root_macro_id",
    "macro_id",
    "macro_ids",
    "primary_macro_id",
    "child_macro_id",
    "body_macro",
    "restore_body_macro",
    "macro_absorbed",
    "macro_value",
    "macro_prompt",
    "MacroPrompt",
    "MacroPromptPermission",
    "MacroPromptAttachment",
    "MACRO_AI",
    "MACRO_CODER",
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

# Workflow files belonging to upstream Macro's AWS/Pulumi/Cloudflare deployment and release watchers
# whose automatic `push:` and `schedule:` triggers must be neutralized in the Rox fork.
UPSTREAM_WORKFLOWS_DISABLE_AUTO_TRIGGERS: frozenset[str] = frozenset({
    "deploy_on_push.yml",
    "deploy_all_services.yml",
    "deploy_web_app.yml",
    "deploy_website.yml",
    "deploy_sync_service.yml",
    "deploy_mcp_chatgpt_worker.yml",
    "deploy_ai_editing_worker.yml",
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
    r"\b(?:macro_[A-Za-z0-9_]+|Macro[A-Z][A-Za-z0-9_]*|MACRO_[A-Z0-9_]+|tryMacro[A-Z][A-Za-z0-9_]*|hideIncompleteMacro[A-Za-z0-9_]*)\b"
)


def transform_identifier_token(token: str) -> str:
    """Deterministically transform a matched code identifier token if not preserved."""
    if token in PRESERVED_IDENTIFIERS:
        return token
    if token in RENAMED_CRATE_BASES:
        # Note: `macro_user_id` is both a crate name AND a SQL/struct field name;
        # `macro_user_id` is in PRESERVED_IDENTIFIERS so generic token scan leaves struct fields
        # untouched, while dedicated Rust import & Cargo manifest rules rewrite the crate reference!
        return map_crate_name(token)
    if token.startswith("macro_"):
        return "rox_" + token[6:]
    if token.startswith("Macro"):
        return "Rox" + token[5:]
    if token.startswith("MACRO_"):
        return "ROX_" + token[6:]
    if token.startswith("tryMacro"):
        return "tryRox" + token[8:]
    if token.startswith("hideIncompleteMacro"):
        return "hideIncompleteRox" + token[19:]
    return token

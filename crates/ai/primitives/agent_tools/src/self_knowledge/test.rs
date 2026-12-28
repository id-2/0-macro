use super::ABOUT_MACRO;

/// A cached copy of an older docs page once taught the model a webhook
/// design that no longer exists; the about page must give the current steps.
#[test]
fn macrod_section_gives_the_current_setup_steps() {
    for step in [
        "First fetch https://rox.one/docs/AI/bring-your-own.md",
        "never give an install command from memory",
        "Run `roxd`",
        "**Quickstart**",
        "**Workspace**",
        "Claude Code in herdr",
        "Codex in herdr",
        "**Create and pair**",
        "**Settings → Machines → New machine**",
        "**Look up**",
        "**Approve**",
        "**Settings → Agents**",
        "**Add agent**",
        "**On your machine** under **Where it runs**",
        "dials out to Rox",
        "On a cloud server",
        "https://rox.one/docs/AI/bring-your-own",
    ] {
        assert!(ABOUT_MACRO.contains(step), "about page is missing {step:?}");
    }
}

#[test]
fn about_page_never_teaches_the_retired_webhook_setup() {
    for retired in [
        "macro-events",
        "8790",
        "bot_token",
        "bot_scope",
        "public_url",
        "available soon",
        "Make this bot a coding agent",
        "npx -y @agentclientprotocol",
        "macro.toml",
        "trycloudflare",
    ] {
        assert!(
            !ABOUT_MACRO.contains(retired),
            "about page mentions retired setup detail {retired:?}"
        );
    }
}

/// The installer may not be published; only the docs page follows the switch.
#[test]
fn about_page_hands_out_no_install_command() {
    for command in ["macrod-install", "curl -fsSL", "| iex"] {
        assert!(
            !ABOUT_MACRO.contains(command),
            "about page gives an install command: {command:?}"
        );
    }
}

#[test]
fn about_page_reads_docs_from_the_canonical_host() {
    let stale_links: Vec<&str> = ABOUT_MACRO
        .split_whitespace()
        .filter(|word| word.contains("https://docs.rox.one"))
        .collect();
    assert!(
        stale_links.is_empty(),
        "docs.rox.one only redirects to rox.one/docs, and fetched copies of it are stale: {stale_links:?}"
    );
}

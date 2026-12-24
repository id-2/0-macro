"""Environment-driven configuration for rox-automation (zero hardcoded secrets or private IPs)."""

from __future__ import annotations

import os
import shlex
import shutil
from dataclasses import dataclass, field


def _split_csv(value: str | None) -> tuple[str, ...]:
    if not value:
        return ()
    return tuple(item.strip() for item in value.split(",") if item.strip())


def _parse_bool(value: str | None, default: bool = False) -> bool:
    if value is None or value.strip() == "":
        return default
    return value.strip().lower() in ("1", "true", "yes", "on")


@dataclass(frozen=True)
class Config:
    # HTTP webhook server
    host: str = "127.0.0.1"
    port: int = 8790
    public_base_url: str = "https://hooks.rox.one"
    app_url: str = "https://app.rox.one"

    # Durable SQLite state & git worktrees
    db_path: str = "/opt/rox-stack/automation-state.db"
    repo_dir: str = "/opt/0-macro"
    worktree_base_dir: str = "/opt/rox-worktrees"
    default_branch: str = "main"

    # GitHub
    github_repo: str = "id-2/0-macro"
    github_token: str = ""
    github_webhook_secret: str = ""
    github_allowed_authors: tuple[str, ...] = ("id-2",)

    # Linear
    linear_api_key: str = ""
    linear_webhook_secret: str = ""
    linear_team_key: str = "ASI"
    linear_project_id: str = "9699e7e1-85cf-490b-971f-3e9b2ac8ecfe"
    # Operator must verify the destination ACL separately before setting this pin.
    private_linear_intake_project_id: str = ""
    linear_ready_label: str = "ready-for-agent"
    linear_needs_human_label: str = "needs-human"
    linear_source_group_name: str = "Source"

    # Slack (Socket Mode + Web API)
    slack_app_token: str = ""
    slack_bot_token: str = ""
    slack_bot_user_id: str = ""
    slack_intake_channels: tuple[str, ...] = ("C0CQKGD4KH6",)
    slack_mention_channels: tuple[str, ...] = ()
    slack_allowed_users: tuple[str, ...] = ("U0CPU8SS7A8",)
    slack_pr_channel: str = "C0CPUSC926Q"
    slack_deliverables_channel: str = "C0CPR00GX0S"
    slack_approvals_channel: str = "C0CPJU5L1PD"
    slack_sessions_channel: str = "C0CPR0035GS"
    slack_failures_channel: str = "C0CPR00HQ7L"
    slack_socket_enabled: bool = True
    slack_poll_enabled: bool = True
    slack_poll_interval_seconds: int = 10

    # DeepWiki & LLM enrichment / worker
    deepwiki_mcp_url: str = "https://mcp.deepwiki.com/mcp"
    llm_api_base: str = ""
    llm_api_key: str = ""
    llm_model: str = "rox/rox-r1-max"

    # Worker execution & safety controls
    max_concurrent_issues: int = 2
    reconcile_interval_seconds: int = 900
    pause_autonomous_dispatch: bool = False
    worker_cmd: str = ""
    worker_timeout_seconds: int = 1800
    test_command: str = ""
    extra_privacy_patterns: tuple[str, ...] = field(default_factory=tuple)

    # Review -> merge -> release -> next task; off until the host is accepted
    review_sequence: bool = False
    github_reviewers: tuple[str, ...] = ()
    release_cmd: str = ""
    release_timeout_seconds: int = 14400

    def __post_init__(self) -> None:
        if self.review_sequence and not (self.github_reviewers and self.release_cmd):
            raise ValueError("ROX_REVIEW_SEQUENCE requires GITHUB_REVIEWERS and ROX_RELEASE_CMD")
        # A mistyped command would otherwise use up the only release attempt of a merge SHA.
        if self.review_sequence and shutil.which(shlex.split(self.release_cmd)[0]) is None:
            raise ValueError("ROX_RELEASE_CMD does not start with an executable")

    @classmethod
    def from_env(cls, env: dict[str, str] | None = None) -> "Config":
        e = os.environ if env is None else env
        return cls(
            host=e.get("ROX_AUTO_HOST", "127.0.0.1"),
            port=int(e.get("ROX_AUTO_PORT", "8790")),
            public_base_url=e.get("ROX_AUTO_PUBLIC_URL", "https://hooks.rox.one").rstrip("/"),
            app_url=e.get("ROX_APP_URL", "https://app.rox.one").rstrip("/"),
            db_path=e.get("ROX_AUTO_DB_PATH", "/opt/rox-stack/automation-state.db"),
            repo_dir=e.get("ROX_AUTO_REPO_DIR", "/opt/0-macro"),
            worktree_base_dir=e.get("ROX_AUTO_WORKTREE_DIR", "/opt/rox-worktrees"),
            default_branch=e.get("ROX_AUTO_DEFAULT_BRANCH", "main"),
            github_repo=e.get("GITHUB_REPO", "id-2/0-macro"),
            github_token=e.get("GITHUB_TOKEN", ""),
            github_webhook_secret=e.get("GITHUB_WEBHOOK_SECRET", ""),
            github_allowed_authors=_split_csv(e.get("GITHUB_ALLOWED_AUTHORS", "id-2")),
            linear_api_key=e.get("LINEAR_API_KEY", ""),
            linear_webhook_secret=e.get("LINEAR_WEBHOOK_SECRET", ""),
            linear_team_key=e.get("LINEAR_TEAM_KEY", "ASI"),
            linear_project_id=e.get("LINEAR_PROJECT_ID", "9699e7e1-85cf-490b-971f-3e9b2ac8ecfe"),
            private_linear_intake_project_id=e.get("ROX_PRIVATE_LINEAR_INTAKE_PROJECT_ID", "").strip(),
            linear_ready_label=e.get("LINEAR_READY_LABEL", "ready-for-agent"),
            linear_needs_human_label=e.get("LINEAR_NEEDS_HUMAN_LABEL", "needs-human"),
            linear_source_group_name=e.get("LINEAR_SOURCE_GROUP_NAME", "Source"),
            slack_app_token=e.get("SLACK_ROX_APP_TOKEN", ""),
            slack_bot_token=e.get("SLACK_ROX_BOT_TOKEN", ""),
            slack_bot_user_id=e.get("SLACK_ROX_BOT_USER_ID", ""),
            slack_intake_channels=_split_csv(e.get("SLACK_INTAKE_CHANNELS", "C0CQKGD4KH6")),
            slack_mention_channels=_split_csv(e.get("SLACK_MENTION_CHANNELS", "")),
            slack_allowed_users=_split_csv(e.get("SLACK_ALLOWED_USERS", "U0CPU8SS7A8")),
            slack_pr_channel=e.get("SLACK_PR_CHANNEL", "C0CPUSC926Q"),
            slack_deliverables_channel=e.get("SLACK_DELIVERABLES_CHANNEL", "C0CPR00GX0S"),
            slack_approvals_channel=e.get("SLACK_APPROVALS_CHANNEL", "C0CPJU5L1PD"),
            slack_sessions_channel=e.get("SLACK_SESSIONS_CHANNEL", "C0CPR0035GS"),
            slack_failures_channel=e.get("SLACK_FAILURES_CHANNEL", "C0CPR00HQ7L"),
            slack_socket_enabled=_parse_bool(e.get("SLACK_SOCKET_ENABLED"), default=True),
            slack_poll_enabled=_parse_bool(e.get("SLACK_POLL_ENABLED"), default=True),
            slack_poll_interval_seconds=max(5, int(e.get("SLACK_POLL_INTERVAL_SECONDS", "10"))),
            deepwiki_mcp_url=e.get("DEEPWIKI_MCP_URL", "https://mcp.deepwiki.com/mcp"),
            llm_api_base=e.get("ROX_API_BASE", "").rstrip("/"),
            llm_api_key=e.get("ROX_API_KEY", ""),
            llm_model=e.get("ROX_LLM_MODEL", "rox/rox-r1-max"),
            max_concurrent_issues=max(1, int(e.get("MAX_CONCURRENT_ISSUES", "2"))),
            reconcile_interval_seconds=max(60, int(e.get("RECONCILE_INTERVAL_SECONDS", "900"))),
            pause_autonomous_dispatch=_parse_bool(e.get("PAUSE_AUTONOMOUS_DISPATCH"), default=False),
            worker_cmd=e.get("WORKER_CMD", "").strip(),
            worker_timeout_seconds=max(60, int(e.get("WORKER_TIMEOUT_SECONDS", "1800"))),
            test_command=e.get("ROX_TEST_COMMAND", "").strip(),
            extra_privacy_patterns=_split_csv(e.get("EXTRA_PRIVACY_PATTERNS", "")),
            review_sequence=_parse_bool(e.get("ROX_REVIEW_SEQUENCE"), default=False),
            github_reviewers=_split_csv(e.get("GITHUB_REVIEWERS", "")),
            release_cmd=e.get("ROX_RELEASE_CMD", "").strip(),
            release_timeout_seconds=max(60, int(e.get("ROX_RELEASE_TIMEOUT_SECONDS", "14400"))),
        )

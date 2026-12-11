"""Mandatory 5-section PR Evidence & Artifacts Contract renderer and validator."""

from __future__ import annotations

import re
from dataclasses import dataclass

from .security import scan_and_redact_public_text

REQUIRED_SECTIONS: tuple[str, ...] = (
    "## 1. Objective & Traceability",
    "## 2. Expected vs. Observed Results",
    "## 3. Executed Verification Commands",
    "## 4. Artifacts & Proofs",
    "## 5. Risks, Limitations & Unverified Surfaces",
)


@dataclass(frozen=True)
class CriterionResult:
    criterion: str
    expected: str
    observed: str
    status: str  # PASS | FAIL | PARTIAL
    proof: str


@dataclass(frozen=True)
class CommandProof:
    command: str
    exit_code: int
    duration_s: float
    summary: str


@dataclass(frozen=True)
class EvidenceBundle:
    objective: str
    linear_identifier: str | None
    linear_url: str | None
    github_issue_number: int | None
    slack_permalink: str | None
    criteria: list[CriterionResult]
    commands: list[CommandProof]
    changed_files: list[str]
    artifacts: list[str]
    risks: list[str]
    extra_privacy_literals: tuple[str, ...] = ()


def render_evidence_pr_body(bundle: EvidenceBundle) -> str:
    links: list[str] = []
    if bundle.linear_identifier and bundle.linear_url:
        links.append(f"- **Linear:** [{bundle.linear_identifier}]({bundle.linear_url}) (`Fixes {bundle.linear_identifier}`)")
    elif bundle.linear_identifier:
        links.append(f"- **Linear:** `Fixes {bundle.linear_identifier}`")
    if bundle.github_issue_number is not None:
        links.append(f"- **GitHub Issue:** `Resolves #{bundle.github_issue_number}`")
    if bundle.slack_permalink:
        links.append(f"- **Slack Intake:** {bundle.slack_permalink}")
    if not links:
        links.append("- **Origin:** Autonomous task execution")

    criteria_rows = [
        "| Criterion | Expected | Observed | Status | Proof |",
        "|---|---|---|---|---|",
    ]
    for c in bundle.criteria:
        criteria_rows.append(
            f"| {c.criterion} | {c.expected} | {c.observed} | **{c.status}** | {c.proof} |"
        )

    cmd_rows = [
        "| Command | Exit Code | Duration | Summary |",
        "|---|---|---|---|",
    ]
    for cmd in bundle.commands:
        safe_cmd = cmd.command.replace("|", "\\|")
        safe_sum = cmd.summary.replace("|", "\\|").replace("\n", " ")
        cmd_rows.append(f"| `{safe_cmd}` | `{cmd.exit_code}` | `{cmd.duration_s:.1f}s` | {safe_sum} |")

    changed_block = "\n".join(f"- `{p}`" for p in bundle.changed_files) if bundle.changed_files else "- None"
    artifacts_block = "\n".join(f"- {a}" for a in bundle.artifacts) if bundle.artifacts else "- Diff & test logs captured above"
    risks_block = "\n".join(f"- {r}" for r in bundle.risks) if bundle.risks else "- None identified within verified scope."

    raw_body = "\n".join(
        [
            "## 1. Objective & Traceability",
            "",
            bundle.objective.strip(),
            "",
            *links,
            "",
            "## 2. Expected vs. Observed Results",
            "",
            *criteria_rows,
            "",
            "## 3. Executed Verification Commands",
            "",
            *cmd_rows,
            "",
            "## 4. Artifacts & Proofs",
            "",
            "### Changed Files",
            changed_block,
            "",
            "### Evidence & Logs",
            artifacts_block,
            "",
            "## 5. Risks, Limitations & Unverified Surfaces",
            "",
            risks_block,
            "",
        ]
    )
    return scan_and_redact_public_text(raw_body, bundle.extra_privacy_literals).redacted_text


@dataclass(frozen=True)
class EvidenceValidation:
    ok: bool
    errors: list[str]


def validate_evidence_pr_body(body: str, extra_privacy_literals: tuple[str, ...] = ()) -> EvidenceValidation:
    """Strictly validate that a PR body fulfills all 5 Evidence Contract sections before Ready-for-Review."""
    errors: list[str] = []
    for heading in REQUIRED_SECTIONS:
        if heading not in body:
            errors.append(f"Missing required section: {heading}")

    if re.search(r"\b(?:TBD|TODO_EVIDENCE|<fill[- ]in>)\b", body, re.IGNORECASE):
        errors.append("Unfilled placeholder marker found in PR evidence body")

    if not re.search(r"\|\s*`0`\s*\|", body):
        errors.append("Section 3 must include at least one executed verification command with exit code `0`")

    if re.search(r"\|\s*\*\*FAIL\*\*\s*\|", body):
        errors.append("Section 2 contains a FAIL criterion; PR must stay Draft with needs-human")

    privacy = scan_and_redact_public_text(body, extra_privacy_literals)
    if not privacy.clean:
        errors.append(f"Public-repo privacy scan failed: {', '.join(privacy.findings)}")

    return EvidenceValidation(ok=len(errors) == 0, errors=errors)

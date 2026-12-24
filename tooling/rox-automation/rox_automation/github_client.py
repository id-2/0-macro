"""Zero-dependency GitHub REST & GraphQL client for id-2/0-macro automation."""

from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any, Callable, Optional


@dataclass(frozen=True)
class GitHubIssue:
    number: int
    title: str
    body: str
    html_url: str
    state: str
    labels: tuple[str, ...]
    author_login: str
    author_association: str
    is_pull_request: bool = False


@dataclass(frozen=True)
class GitHubPR:
    number: int
    node_id: str
    html_url: str
    draft: bool
    state: str


RestTransport = Callable[[str, str, Optional[dict[str, Any]]], Any]


class GitHubClient:
    """GitHub REST + GraphQL client using standard library urllib."""

    API_BASE = "https://api.github.com"

    def __init__(self, repo: str, token: str, transport: RestTransport | None = None) -> None:
        self.repo = repo
        self.token = token
        self._transport = transport

    def _request(self, method: str, path: str, body: dict[str, Any] | None = None) -> Any:
        if self._transport is not None:
            return self._transport(method, path, body)
        url = f"{self.API_BASE}{path}" if path.startswith("/") else path
        data = None if body is None else json.dumps(body).encode("utf-8")
        headers = {
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": "rox-automation/1.0",
        }
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        if data is not None:
            headers["Content-Type"] = "application/json"
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=25) as resp:
                raw = resp.read().decode("utf-8")
                return json.loads(raw) if raw.strip() else {}
        except urllib.error.HTTPError as e:
            detail = e.read().decode("utf-8", errors="replace")[:400]
            raise RuntimeError(f"GitHub {method} {path} HTTP {e.code}: {detail}") from None

    def _parse_issue(self, raw: dict[str, Any]) -> GitHubIssue:
        return GitHubIssue(
            number=int(raw["number"]),
            title=raw.get("title") or "",
            body=raw.get("body") or "",
            html_url=raw.get("html_url") or "",
            state=raw.get("state") or "",
            labels=tuple(l["name"] for l in (raw.get("labels") or []) if isinstance(l, dict) and l.get("name")),
            author_login=(raw.get("user") or {}).get("login") or "",
            author_association=raw.get("author_association") or "NONE",
            is_pull_request="pull_request" in raw,
        )

    def create_issue(self, *, title: str, body: str, labels: list[str] | None = None) -> GitHubIssue:
        payload: dict[str, Any] = {"title": title, "body": body}
        if labels:
            payload["labels"] = labels
        res = self._request("POST", f"/repos/{self.repo}/issues", payload)
        return self._parse_issue(res)

    def get_issue(self, issue_number: int) -> GitHubIssue:
        res = self._request("GET", f"/repos/{self.repo}/issues/{issue_number}")
        return self._parse_issue(res)

    def add_labels(self, issue_number: int, labels: list[str]) -> None:
        if not labels:
            return
        self._request("POST", f"/repos/{self.repo}/issues/{issue_number}/labels", {"labels": labels})

    def comment_issue(self, issue_number: int, body: str) -> dict[str, Any]:
        return self._request("POST", f"/repos/{self.repo}/issues/{issue_number}/comments", {"body": body})

    def create_pull_request(
        self,
        *,
        title: str,
        body: str,
        head: str,
        base: str = "main",
        draft: bool = True,
    ) -> GitHubPR:
        res = self._request(
            "POST",
            f"/repos/{self.repo}/pulls",
            {"title": title, "body": body, "head": head, "base": base, "draft": draft},
        )
        return GitHubPR(
            number=int(res["number"]),
            node_id=res.get("node_id") or "",
            html_url=res.get("html_url") or "",
            draft=res.get("draft") is True,
            state=res.get("state") or "",
        )

    def get_pull_request(self, pr_number: int) -> dict[str, Any]:
        return self._request("GET", f"/repos/{self.repo}/pulls/{pr_number}")

    def list_reviews(self, pr_number: int) -> list[dict[str, Any]]:
        """Every review, oldest first. A partial list could hide a newer change request."""
        reviews: list[dict[str, Any]] = []
        for page in range(1, 11):
            batch = self._request("GET", f"/repos/{self.repo}/pulls/{pr_number}/reviews?per_page=100&page={page}")
            reviews += batch
            if len(batch) < 100:
                return reviews
        raise RuntimeError("Pull request has too many reviews to read")

    def list_statuses(self, sha: str) -> list[dict[str, Any]]:
        """The newest 100 commit statuses, newest first."""
        return self._request("GET", f"/repos/{self.repo}/commits/{sha}/statuses?per_page=100")

    def list_check_runs(self, sha: str, name: str) -> dict[str, Any]:
        """Every run of one check, including those a re-run replaced."""
        query = urllib.parse.urlencode({"check_name": name, "filter": "all", "per_page": 100})
        return self._request("GET", f"/repos/{self.repo}/commits/{sha}/check-runs?{query}")

    def update_pull_request(self, pr_number: int, *, title: str | None = None, body: str | None = None) -> GitHubPR:
        payload: dict[str, Any] = {}
        if title is not None:
            payload["title"] = title
        if body is not None:
            payload["body"] = body
        res = self._request("PATCH", f"/repos/{self.repo}/pulls/{pr_number}", payload)
        return GitHubPR(
            number=int(res["number"]),
            node_id=res.get("node_id") or "",
            html_url=res.get("html_url") or "",
            draft=bool(res.get("draft", False)),
            state=res.get("state") or "open",
        )

    def mark_pull_request_ready(self, pr_node_id: str) -> None:
        """Promote a Draft PR to Ready for Review via GitHub GraphQL API."""
        query = """
        mutation($id: ID!) {
          markPullRequestReadyForReview(input: { pullRequestId: $id }) {
            pullRequest { id isDraft }
          }
        }
        """
        res = self._request("POST", "/graphql", {"query": query, "variables": {"id": pr_node_id}})
        ready = (((res.get("data") or {}).get("markPullRequestReadyForReview") or {}).get("pullRequest") or {})
        if res.get("errors") or ready.get("id") != pr_node_id or ready.get("isDraft") is not False:
            raise RuntimeError("GitHub did not confirm the pull request is ready")

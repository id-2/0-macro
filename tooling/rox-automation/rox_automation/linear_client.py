"""Linear GraphQL client implementing linear-solutions Guides 01, 02, and 03."""

from __future__ import annotations

import json
import urllib.request
from dataclasses import dataclass
from typing import Any, Callable, Optional


@dataclass(frozen=True)
class LinearLabel:
    id: str
    name: str
    is_group: bool
    parent_id: Optional[str]
    team_id: Optional[str]


@dataclass(frozen=True)
class LinearState:
    id: str
    name: str
    type: str


@dataclass(frozen=True)
class LinearIssue:
    id: str
    identifier: str
    title: str
    description: str
    url: str
    branch_name: str
    state_id: Optional[str]
    state_name: Optional[str]
    state_type: Optional[str]
    label_ids: tuple[str, ...]
    label_names: tuple[str, ...]
    project_id: Optional[str]
    team_id: Optional[str]
    archived_at: Optional[str] = None
    updated_at: Optional[str] = None


TransportFn = Callable[[str, dict[str, Any]], dict[str, Any]]


class LinearClient:
    """Zero-dependency GraphQL client for Linear API."""

    ENDPOINT = "https://api.linear.app/graphql"

    def __init__(self, api_key: str, transport: TransportFn | None = None) -> None:
        self.api_key = api_key
        self._transport = transport
        self._team_cache: dict[str, str] = {}

    def graphql(self, query: str, variables: dict[str, Any] | None = None) -> dict[str, Any]:
        if self._transport is not None:
            data = self._transport(query, variables or {})
        else:
            payload = json.dumps({"query": query, "variables": variables or {}}).encode("utf-8")
            req = urllib.request.Request(
                self.ENDPOINT,
                data=payload,
                headers={
                    "Authorization": self.api_key,
                    "Content-Type": "application/json",
                    "User-Agent": "rox-automation/1.0",
                },
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=25) as resp:
                data = json.loads(resp.read().decode("utf-8"))
        if data.get("errors"):
            raise RuntimeError(f"Linear GraphQL error: {data['errors']}")
        return data["data"]

    def resolve_team_uuid(self, team_key_or_uuid: str) -> str:
        """Guide 01: Mutations require team UUID; resolve from key via team(id:)."""
        if team_key_or_uuid in self._team_cache:
            return self._team_cache[team_key_or_uuid]
        data = self.graphql(
            "query($id: String!) { team(id: $id) { id key name } }",
            {"id": team_key_or_uuid},
        )
        team = data.get("team")
        if not team:
            raise RuntimeError(f"Linear team not found: {team_key_or_uuid}")
        self._team_cache[team_key_or_uuid] = team["id"]
        self._team_cache[team["key"]] = team["id"]
        return team["id"]

    def list_workflow_states(self, team_uuid: str) -> list[LinearState]:
        data = self.graphql(
            """
            query($id: String!) {
              team(id: $id) {
                states { nodes { id name type } }
              }
            }
            """,
            {"id": team_uuid},
        )
        nodes = ((data.get("team") or {}).get("states") or {}).get("nodes") or []
        return [LinearState(id=n["id"], name=n["name"], type=n["type"]) for n in nodes]

    def resolve_state_id(self, team_uuid: str, *, preferred_type: str, preferred_name: str | None = None) -> Optional[str]:
        """Guide 01: Resolve workflow state reliably by state.type (with optional name preference)."""
        states = self.list_workflow_states(team_uuid)
        if preferred_name:
            for st in states:
                if st.name.lower() == preferred_name.lower():
                    return st.id
        for st in states:
            if st.type == preferred_type:
                return st.id
        return None

    def list_labels(self, team_uuid: str | None = None) -> list[LinearLabel]:
        labels: list[LinearLabel] = []
        cursor = None
        while True:
            data = self.graphql(
                """
                query($after: String) {
                  issueLabels(first: 250, after: $after) {
                    nodes { id name isGroup parent { id } team { id } }
                    pageInfo { hasNextPage endCursor }
                  }
                }
                """,
                {"after": cursor},
            )
            conn = data["issueLabels"]
            for n in conn["nodes"]:
                t_id = (n.get("team") or {}).get("id")
                if team_uuid is None or t_id in (None, team_uuid):
                    labels.append(
                        LinearLabel(
                            id=n["id"],
                            name=n["name"],
                            is_group=bool(n.get("isGroup")),
                            parent_id=(n.get("parent") or {}).get("id"),
                            team_id=t_id,
                        )
                    )
            if not conn["pageInfo"]["hasNextPage"]:
                break
            cursor = conn["pageInfo"]["endCursor"]
        return labels

    def ensure_label(
        self,
        *,
        name: str,
        team_uuid: str,
        color: str = "#5e6ad2",
        description: str = "",
        is_group: bool = False,
        parent_id: str | None = None,
        existing: list[LinearLabel] | None = None,
    ) -> LinearLabel:
        """Guide 01: Resolve or create label/group before issueCreate."""
        pool = existing if existing is not None else self.list_labels(team_uuid)
        for lbl in pool:
            if lbl.name.lower() == name.lower() and lbl.is_group == is_group:
                return lbl
        inp: dict[str, Any] = {
            "name": name,
            "color": color,
            "description": description,
            "isGroup": is_group,
            "teamId": team_uuid,
        }
        if parent_id:
            inp["parentId"] = parent_id
        res = self.graphql(
            """
            mutation($input: IssueLabelCreateInput!) {
              issueLabelCreate(input: $input) {
                success
                issueLabel { id name isGroup parent { id } team { id } }
              }
            }
            """,
            {"input": inp},
        )["issueLabelCreate"]
        if not res.get("success"):
            raise RuntimeError(f"issueLabelCreate failed for {name}")
        n = res["issueLabel"]
        created = LinearLabel(
            id=n["id"],
            name=n["name"],
            is_group=bool(n.get("isGroup")),
            parent_id=(n.get("parent") or {}).get("id"),
            team_id=(n.get("team") or {}).get("id"),
        )
        pool.append(created)
        return created

    def resolve_valid_label_ids(
        self,
        team_uuid: str,
        desired_names: list[str],
        *,
        group_children: dict[str, str] | None = None,
    ) -> list[str]:
        """Guide 01: Strictly resolve label IDs, exclude group parents, enforce max 1 child per group."""
        pool = self.list_labels(team_uuid)
        chosen: list[LinearLabel] = []
        used_groups: set[str] = set()

        for raw_name in desired_names:
            match = next((l for l in pool if l.name.lower() == raw_name.lower() and not l.is_group), None)
            if match is None:
                continue
            if match.parent_id:
                if match.parent_id in used_groups:
                    continue
                used_groups.add(match.parent_id)
            if all(c.id != match.id for c in chosen):
                chosen.append(match)

        for group_name, child_name in (group_children or {}).items():
            group = self.ensure_label(
                name=group_name, team_uuid=team_uuid, is_group=True, existing=pool
            )
            if group.id in used_groups:
                continue
            child = self.ensure_label(
                name=child_name, team_uuid=team_uuid, is_group=False, parent_id=group.id, existing=pool
            )
            used_groups.add(group.id)
            if all(c.id != child.id for c in chosen):
                chosen.append(child)

        return [l.id for l in chosen]

    def _parse_issue(self, n: dict[str, Any]) -> LinearIssue:
        st = n.get("state") or {}
        lbls = (n.get("labels") or {}).get("nodes") or []
        return LinearIssue(
            id=n["id"],
            identifier=n["identifier"],
            title=n.get("title") or "",
            description=n.get("description") or "",
            url=n.get("url") or "",
            branch_name=n.get("branchName") or "",
            state_id=st.get("id"),
            state_name=st.get("name"),
            state_type=st.get("type"),
            label_ids=tuple(l["id"] for l in lbls),
            label_names=tuple(l["name"] for l in lbls),
            project_id=(n.get("project") or {}).get("id"),
            team_id=(n.get("team") or {}).get("id"),
            archived_at=n.get("archivedAt"),
            updated_at=n.get("updatedAt"),
        )

    def get_issue(self, issue_id_or_identifier: str) -> Optional[LinearIssue]:
        data = self.graphql(
            """
            query($id: String!) {
              issue(id: $id) {
                id identifier title description url branchName archivedAt updatedAt
                state { id name type }
                labels { nodes { id name } }
                project { id }
                team { id }
              }
            }
            """,
            {"id": issue_id_or_identifier},
        )
        n = data.get("issue")
        return self._parse_issue(n) if n else None

    def create_issue(
        self,
        *,
        team_uuid: str,
        title: str,
        description: str,
        project_id: str | None = None,
        state_id: str | None = None,
        label_ids: list[str] | None = None,
        priority: int | None = None,
    ) -> LinearIssue:
        inp: dict[str, Any] = {
            "teamId": team_uuid,
            "title": title,
            "description": description,
        }
        if project_id:
            inp["projectId"] = project_id
        if state_id:
            inp["stateId"] = state_id
        if label_ids:
            inp["labelIds"] = label_ids
        if priority is not None:
            inp["priority"] = priority
        res = self.graphql(
            """
            mutation($input: IssueCreateInput!) {
              issueCreate(input: $input) {
                success
                issue {
                  id identifier title description url branchName archivedAt updatedAt
                  state { id name type }
                  labels { nodes { id name } }
                  project { id }
                  team { id }
                }
              }
            }
            """,
            {"input": inp},
        )["issueCreate"]
        if not res.get("success") or not res.get("issue"):
            raise RuntimeError("Linear issueCreate failed")
        return self._parse_issue(res["issue"])

    def update_issue_safe(
        self,
        issue_id: str,
        *,
        state_id: str | None = None,
        add_label_ids: list[str] | None = None,
        remove_label_ids: list[str] | None = None,
        description: str | None = None,
        title: str | None = None,
    ) -> LinearIssue:
        """Guide 02: Non-destructive label update — always fetch current labels, merge/remove, send full labelIds."""
        inp: dict[str, Any] = {}
        if state_id is not None:
            inp["stateId"] = state_id
        if description is not None:
            inp["description"] = description
        if title is not None:
            inp["title"] = title

        if add_label_ids or remove_label_ids:
            current = self.get_issue(issue_id)
            if current is None:
                raise RuntimeError(f"Issue not found for update: {issue_id}")
            remove_set = set(remove_label_ids or [])
            merged: list[str] = [lid for lid in current.label_ids if lid not in remove_set]
            for lid in add_label_ids or []:
                if lid not in merged:
                    merged.append(lid)
            inp["labelIds"] = merged

        res = self.graphql(
            """
            mutation($id: String!, $input: IssueUpdateInput!) {
              issueUpdate(id: $id, input: $input) {
                success
                issue {
                  id identifier title description url branchName archivedAt updatedAt
                  state { id name type }
                  labels { nodes { id name } }
                  project { id }
                  team { id }
                }
              }
            }
            """,
            {"id": issue_id, "input": inp},
        )["issueUpdate"]
        if not res.get("success") or not res.get("issue"):
            raise RuntimeError(f"Linear issueUpdate failed for {issue_id}")
        return self._parse_issue(res["issue"])

    def add_comment(self, issue_id: str, body: str) -> str:
        res = self.graphql(
            """
            mutation($input: CommentCreateInput!) {
              commentCreate(input: $input) {
                success
                comment { id }
              }
            }
            """,
            {"input": {"issueId": issue_id, "body": body}},
        )["commentCreate"]
        if not res.get("success"):
            raise RuntimeError(f"Linear commentCreate failed for {issue_id}")
        return res["comment"]["id"]

    def attach_url(self, issue_id: str, title: str, url: str) -> str:
        res = self.graphql(
            """
            mutation($input: AttachmentCreateInput!) {
              attachmentCreate(input: $input) {
                success
                attachment { id }
              }
            }
            """,
            {"input": {"issueId": issue_id, "title": title, "url": url}},
        )["attachmentCreate"]
        if not res.get("success"):
            raise RuntimeError(f"Linear attachmentCreate failed for {issue_id}")
        return res["attachment"]["id"]

    def list_ready_issues(self, *, team_uuid: str, label_name: str, project_id: str | None = None) -> list[LinearIssue]:
        """Find unstarted issues with the opt-in label for reconciliation."""
        flt: dict[str, Any] = {
            "team": {"id": {"eq": team_uuid}},
            "labels": {"name": {"eqIgnoreCase": label_name}},
            "state": {"type": {"eq": "unstarted"}},
        }
        if project_id:
            flt["project"] = {"id": {"eq": project_id}}
        data = self.graphql(
            """
            query($filter: IssueFilter) {
              issues(filter: $filter, first: 50) {
                nodes {
                  id identifier title description url branchName archivedAt updatedAt
                  state { id name type }
                  labels { nodes { id name } }
                  project { id }
                  team { id }
                }
              }
            }
            """,
            {"filter": flt},
        )
        return [self._parse_issue(n) for n in (data.get("issues") or {}).get("nodes") or []]

    def create_webhook(
        self,
        *,
        url: str,
        team_uuid: str,
        label: str = "Rox Automation Orchestrator",
        resource_types: list[str] | None = None,
    ) -> dict[str, Any]:
        """Guide 03: Register Linear webhook via webhookCreate."""
        res = self.graphql(
            """
            mutation($input: WebhookCreateInput!) {
              webhookCreate(input: $input) {
                success
                webhook { id url secret enabled label resourceTypes }
              }
            }
            """,
            {
                "input": {
                    "url": url,
                    "teamId": team_uuid,
                    "resourceTypes": resource_types or ["Issue", "Comment"],
                    "enabled": True,
                    "label": label,
                }
            },
        )["webhookCreate"]
        if not res.get("success"):
            raise RuntimeError("Linear webhookCreate failed")
        return res["webhook"]

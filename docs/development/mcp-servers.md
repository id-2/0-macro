# Agent MCP servers

The repository registers its MCP servers once per harness: `.mcp.json` (Claude
Code), `.cursor/mcp.json` (Cursor) and `opencode.json` (opencode). Add or change
a server in all three. Start the harness
inside `nix develop` so local commands resolve.

| Server | What it reaches |
| --- | --- |
| `chrome-devtools` | The local agent browser on `127.0.0.1:9222`; see [running locally](running-locally.md#tracing-logs-and-the-debug-browser). |
| `grafana` | The local LGTM Grafana on `localhost:3001`. |
| `macro`, `posthog`, `datadog` | Hosted servers that sign in with OAuth. `macro` is Claude Code only, `datadog` opencode only. |

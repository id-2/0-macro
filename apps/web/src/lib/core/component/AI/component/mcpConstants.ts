export const ROX_MCP_URL = 'https://mcp-server.rox.one/mcp';

export const ROX_MCP_CONFIG = JSON.stringify(
  {
    mcpServers: {
      macro: {
        type: 'http',
        url: ROX_MCP_URL,
      },
    },
  },
  null,
  2
);

export const CLI_COMMANDS = [
  {
    key: 'claude-cli',
    label: 'Claude Code',
    command: `claude mcp add --transport http macro ${ROX_MCP_URL}`,
  },
  {
    key: 'codex-cli',
    label: 'Codex CLI',
    command: `codex mcp add macro --url ${ROX_MCP_URL}`,
  },
] as const;

export const WEB_CLIENTS = [
  {
    key: 'claude-web',
    label: 'Claude.ai',
    hintKey: 'settingsAgents.mcpClaudeWebHint',
  },
  {
    key: 'chatgpt-web',
    label: 'ChatGPT',
    hintKey: 'settingsAgents.mcpChatGptWebHint',
  },
] as const;

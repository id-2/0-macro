import { describe, expect, it } from 'vitest';
import {
  type AgentSetupCopy,
  agentSetupMarkdown,
  markdownParts,
} from './agent-setup-markdown';

const COPY = new Proxy({} as AgentSetupCopy, {
  get: (_, key) => String(key),
});

describe('agentSetupMarkdown', () => {
  it('shows how to import the Rox SDK and use an environment API key', () => {
    const markdown = agentSetupMarkdown({
      copy: COPY,
      apiKey: 'token',
      teamJoinFailed: false,
      openAppUrl: 'https://app.test/done',
    });

    expect(markdown).toContain('export ROX_API_KEY="<your token>"');
    expect(markdown).toContain(
      '## setProfile\n\n```ts\nimport { Rox } from "@rox-one/sdk";\n\nconst rox = new Rox({});'
    );
  });

  it('sends the agent through roxd setup with clickable docs and source', () => {
    const markdown = agentSetupMarkdown({
      copy: COPY,
      apiKey: 'token',
      teamJoinFailed: false,
      openAppUrl: 'https://app.test/done',
    });

    expect(markdown).toContain(
      '--config ~/.roxd/agent.toml --agent <agent id>'
    );
    expect(markdown).toContain("harnesses.pairing('<code>').approve()");
    expect(
      markdownParts(markdown).flatMap((part) =>
        part.t === 'link' ? [part.url] : []
      )
    ).toEqual(
      expect.arrayContaining([
        'https://docs.rox.one/AI/bring-your-own',
        'https://github.com/agisota/macro/tree/main/crates/coding_agent_worker',
      ])
    );
  });
});

describe('markdownParts', () => {
  it('finds links between text and keeps every other character', () => {
    expect(
      markdownParts('- [Docs](https://docs.test)\n- [SDK](https://sdk.test)\n')
    ).toEqual([
      { t: 'text', text: '- ' },
      { t: 'link', label: 'Docs', url: 'https://docs.test' },
      { t: 'text', text: '\n- ' },
      { t: 'link', label: 'SDK', url: 'https://sdk.test' },
      { t: 'text', text: '\n' },
    ]);
  });

  it('leaves code that only looks close to a link as text', () => {
    const code = 'const list = [a, b]; call(list);';

    expect(markdownParts(code)).toEqual([{ t: 'text', text: code }]);
  });
});

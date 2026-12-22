import { describe, expect, it } from 'vitest';
import {
  type MailSourceSettings,
  mailSourcePlan,
  parseMailSourceScope,
  shellQuote,
} from './mail-import-source';

const target = {
  linkId: '00000000-0000-4000-8000-000000000001',
  apiBase: 'https://mail-api.example.invalid',
};

function settings(
  overrides: Partial<MailSourceSettings> = {}
): MailSourceSettings {
  return {
    provider: 'gmail',
    host: '',
    port: 993,
    username: 'owner@example.invalid',
    scope: [],
    ...overrides,
  };
}

describe('mail source plan', () => {
  it('reads Gmail once with every label and imports into the chosen inbox', () => {
    const plan = mailSourcePlan(settings(), target);
    if (typeof plan === 'string') throw new Error(plan);
    const [first, snapshot, , importPlan, apply] = plan.commands;
    expect(first).toBe('set -e');
    expect(snapshot).toContain('--provider gmail');
    expect(snapshot).toContain('--all-labels');
    expect(snapshot).not.toContain('--host');
    expect(importPlan).toContain(`--mailbox ${target.linkId}`);
    expect(importPlan).toContain(
      '--mapping ~/rox-mail-import/gmail-snapshot/.source.json'
    );
    expect(importPlan).toContain(`gmail-${target.linkId}-plan.json`);
    expect(apply).toContain('rox_import.py apply');
  });

  it('never puts the source password into a command', () => {
    const plan = mailSourcePlan(settings(), target);
    if (typeof plan === 'string') throw new Error(plan);
    expect(JSON.parse(plan.credentials)).toEqual({
      username: 'owner@example.invalid',
      password: '<app password>',
    });
    expect(plan.commands.join('\n')).not.toContain('password');
    const outlook = mailSourcePlan(settings({ provider: 'outlook' }), target);
    if (typeof outlook === 'string') throw new Error(outlook);
    expect(JSON.parse(outlook.credentials)).toEqual({
      username: 'owner@example.invalid',
      bearer: '<OAuth access token>',
    });
  });

  it('quotes selected folders so names stay data', () => {
    const plan = mailSourcePlan(
      settings({
        provider: 'imap',
        host: 'IMAP.Example.invalid',
        port: 143,
        scope: parseMailSourceScope(
          "Projects/2024, Owner's mail\nProjects/2024"
        ),
      }),
      target
    );
    if (typeof plan === 'string') throw new Error(plan);
    expect(plan.commands[1]).toContain(
      `--host imap.example.invalid --port 143`
    );
    expect(plan.commands[1]).toContain(
      `--folder=Projects/2024 --folder='Owner'\\''s mail'`
    );
    expect(shellQuote('a b')).toBe(`'a b'`);
    expect(shellQuote('=cmd')).toBe(`'=cmd'`);
  });

  it('rejects an unusable server before showing commands', () => {
    expect(
      mailSourcePlan(settings({ provider: 'imap', host: 'bad host' }), target)
    ).toBe('host');
    expect(
      mailSourcePlan(
        settings({ provider: 'imap', host: 'imap.example.invalid', port: 0 }),
        target
      )
    ).toBe('port');
    expect(mailSourcePlan(settings({ username: ' ' }), target)).toBe(
      'username'
    );
  });
});

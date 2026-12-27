import { describe, expect, it } from 'vitest';
import {
  type MailSourceSettings,
  mailCatchUpRun,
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

  it('catches up into fresh files after asking what was imported', () => {
    const catchUp = mailCatchUpRun(new Date('2026-12-24T23:11:05.123Z'));
    expect(catchUp).toBe('20261224T231105Z');
    const first = mailSourcePlan(settings(), target);
    const plan = mailSourcePlan(settings(), { ...target, catchUp });
    if (typeof plan === 'string' || typeof first === 'string')
      throw new Error('invalid');
    const [, since, snapshot, ingest, importPlan, apply] = plan.commands;
    const file = `~/rox-mail-import/gmail-${catchUp}-${target.linkId}-since.json`;
    // Rerunning after an interruption keeps the saved position and plan.
    expect(since).toMatch(
      /^\[ -e \S+ \] \|\| python3 .*rox_import\.py since /u
    );
    expect(since).toContain(`--mailbox ${target.linkId}`);
    expect(since).toContain(file);
    expect(snapshot).toContain(`--since ${file}`);
    // The same tag names each message as the first import did.
    expect(snapshot).toContain('--source rox-gmail ');
    expect(ingest).toContain('ingest eml rox-gmail ');
    for (const command of [snapshot, ingest, importPlan, apply])
      expect(command).toContain(`gmail-${catchUp}`);
    expect(first.commands.join('\n')).not.toContain('since');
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

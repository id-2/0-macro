import { describe, expect, it } from 'vitest';
import {
  buildEmailMessageKbPayload,
  buildEmailThreadKbPayload,
  type EmailKbMessageInput,
  type EmailKbRecordPayload,
  saveEmailPayloadToKb,
} from './email-kb-capture';

function makeMessage(
  overrides: Partial<EmailKbMessageInput> = {}
): EmailKbMessageInput {
  return {
    db_id: 'msg_01',
    subject: 'Quarterly Architecture Review',
    from: { name: 'Sender One', email: 'sender@example.org' },
    to: [{ name: 'Recipient One', email: 'recipient@example.org' }],
    cc: [{ name: null, email: 'team@example.org' }],
    sent_at: '2026-04-15T14:30:00Z',
    internal_date_ts: null,
    created_at: '2026-04-15T14:30:05Z',
    is_draft: false,
    operation: null,
    body_rox: null,
    body_text:
      'Key takeaways:\n- Keep local files indexed in place.\n- Route rox://kb/<id> cleanly.',
    body_replyless: null,
    body_html_sanitized: null,
    snippet: null,
    ...overrides,
  };
}

describe('email-kb-capture', () => {
  it('formats a single email into a Universal Inbox KB record with headers, body, and email tag', () => {
    const payload = buildEmailMessageKbPayload(makeMessage());

    expect(payload.title).toBe('Quarterly Architecture Review');
    expect(payload.fileName).toBe('Quarterly Architecture Review.md');
    expect(payload.fileType).toBe('md');
    expect(payload.captureSource).toBe('mail_forward');
    expect(payload.tags).toEqual(['email']);
    expect(payload.from).toBe('Sender One <sender@example.org>');
    expect(payload.to).toBe('Recipient One <recipient@example.org>');
    expect(payload.content).toContain('# Quarterly Architecture Review');
    expect(payload.content).toContain(
      '- **From:** Sender One <sender@example.org>'
    );
    expect(payload.content).toContain(
      '- **To:** Recipient One <recipient@example.org>'
    );
    expect(payload.content).toContain('- **Cc:** team@example.org');
    expect(payload.content).toContain('- **Date:** 2026-04-15T14:30:00Z');
    expect(payload.content).toContain('Keep local files indexed in place.');
  });

  it('converts HTML-only email bodies cleanly while stripping script/style blocks and unsafe filenames', () => {
    const payload = buildEmailMessageKbPayload(
      makeMessage({
        subject: 'Release / Notes: v2.5?',
        body_text: null,
        body_html_sanitized:
          '<style>.x{color:red}</style><script>evil()</script><p>Read the <a href="https://docs.example.org/spec">spec &amp; guide</a>.</p><ul><li>First item</li><li>Second item</li></ul>',
      })
    );

    expect(payload.fileName).toBe('Release Notes v2.5.md');
    expect(payload.content).toContain(
      'Read the [spec & guide](https://docs.example.org/spec).'
    );
    expect(payload.content).toContain('- First item');
    expect(payload.content).not.toContain('evil()');
    expect(payload.content).not.toContain('color:red');
  });

  it('orders multi-message threads chronologically and excludes drafts and deleted messages', () => {
    const newer = makeMessage({
      db_id: 'msg_02',
      from: { name: 'Reply Author', email: 'reply@example.org' },
      sent_at: '2026-04-15T16:00:00Z',
      body_text: 'Follow-up confirmation.',
    });
    const draft = makeMessage({
      db_id: 'msg_03',
      is_draft: true,
      sent_at: '2026-04-15T17:00:00Z',
      body_text: 'Unsent draft note',
    });
    const deleted = makeMessage({
      db_id: 'msg_00',
      operation: { state: 'DELETED' } as EmailKbMessageInput['operation'],
      sent_at: '2026-04-15T12:00:00Z',
      body_text: 'Deleted message text',
    });
    const older = makeMessage({
      db_id: 'msg_01',
      sent_at: '2026-04-15T14:30:00Z',
      body_text: 'Initial proposal.',
    });

    const payload = buildEmailThreadKbPayload({
      fallbackSubject: 'Thread Fallback',
      messages: [newer, draft, deleted, older],
    });

    expect(payload).not.toBeNull();
    expect(payload?.tags).toEqual(['email']);
    expect(payload?.content.indexOf('Initial proposal.')).toBeLessThan(
      payload?.content.indexOf('Follow-up confirmation.') ?? -1
    );
    expect(payload?.content).not.toContain('Unsent draft note');
    expect(payload?.content).not.toContain('Deleted message text');

    expect(
      buildEmailThreadKbPayload({
        fallbackSubject: 'Draft only',
        messages: [draft],
      })
    ).toBeNull();
  });

  it('creates the KB record and invokes success or failure callbacks deterministically', async () => {
    const calls: EmailKbRecordPayload[] = [];
    const successes: string[] = [];
    const failures: unknown[] = [];
    const payload = buildEmailMessageKbPayload(makeMessage());

    const created = await saveEmailPayloadToKb(payload, {
      createRecord: async (cmd) => {
        calls.push(cmd);
        return { id: 'kb_rec_1', uri: 'rox://kb/kb_rec_1' };
      },
      onSuccess: (rec) => successes.push(rec.id),
      onFailure: (err) => failures.push(err),
    });

    expect(created).toEqual({ id: 'kb_rec_1', uri: 'rox://kb/kb_rec_1' });
    expect(calls).toHaveLength(1);
    expect(calls[0]?.tags).toEqual(['email']);
    expect(successes).toEqual(['kb_rec_1']);
    expect(failures).toEqual([]);

    const failedResult = await saveEmailPayloadToKb(payload, {
      createRecord: async () => {
        throw new Error('storage unavailable');
      },
      onSuccess: (rec: { id: string }) => successes.push(rec.id),
      onFailure: (err) => failures.push(err),
    });

    expect(failedResult).toBeNull();
    expect(failures).toHaveLength(1);
  });
});

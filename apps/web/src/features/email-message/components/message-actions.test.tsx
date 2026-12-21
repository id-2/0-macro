import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { EmailMessage } from '../core/email-message';
import { MessageActions } from './message-actions';

afterEach(cleanup);

function makeMessage(overrides: Partial<EmailMessage> = {}): EmailMessage {
  return {
    db_id: 'msg-kb-101',
    is_draft: false,
    subject: 'Architecture review notes',
    body_text: 'Key findings from the weekly architecture review.',
    to: [],
    cc: [],
    bcc: [],
    attachments: [],
    ...overrides,
  } as unknown as EmailMessage;
}

describe('MessageActions Save to Knowledge Base button', () => {
  it('renders Save to Knowledge Base for non-draft messages even without reply permissions and triggers onSaveToKb', () => {
    const onSaveToKb = vi.fn();
    render(() => (
      <MessageActions
        message={makeMessage({ is_draft: false })}
        showActions={true}
        onSaveToKb={onSaveToKb}
      />
    ));

    const saveButton = screen.getByRole('button', {
      name: 'Save to Knowledge Base',
    });
    expect(screen.queryByRole('button', { name: 'Reply' })).toBeNull();
    fireEvent.click(saveButton);
    expect(onSaveToKb).toHaveBeenCalledTimes(1);
  });

  it('hides Save to Knowledge Base on draft messages', () => {
    const onSaveToKb = vi.fn();
    render(() => (
      <MessageActions
        message={makeMessage({ is_draft: true })}
        showActions={true}
        onSaveToKb={onSaveToKb}
      />
    ));

    expect(
      screen.queryByRole('button', { name: 'Save to Knowledge Base' })
    ).toBeNull();
  });
});

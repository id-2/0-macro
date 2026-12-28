import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { chat, messages } from '../tests/fake-capabilities';
import { attachmentProblem } from './attachments';
import {
  canChangeMessage,
  composerNote,
  composerPlaceholder,
  fitsCaption,
  tooLong,
} from './chat';

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

describe('personal sending identity', () => {
  it('lets a shared viewer read while explaining their missing account', () => {
    expect(
      composerNote({ ...chat, canSend: false, sendReason: 'no_account' })
    ).toBe('Connect your WhatsApp to reply');
    expect(
      composerNote({ ...chat, canSend: false, sendReason: 'not_added' })
    ).toBe("Your WhatsApp isn't in this chat");
    expect(
      composerNote({ ...chat, canSend: false, sendReason: 'not_allowed' })
    ).toBe("Your WhatsApp can't post in this chat");
    expect(composerNote(chat)).toBe('Sending as +14155550142');
  });
  it('offers changes only on own messages inside the server window', () => {
    const own = messages[1];
    const now = Date.parse(own.sentAt) + 5000;
    expect(canChangeMessage(own, chat.ownerId, chat, now, 'edit')).toBe(true);
    expect(canChangeMessage(own, 'another-person', chat, now, 'edit')).toBe(
      false
    );
    expect(
      canChangeMessage(own, chat.ownerId, chat, now + 900000, 'edit')
    ).toBe(false);
    expect(
      canChangeMessage(
        { ...own, deleted: true },
        chat.ownerId,
        chat,
        now,
        'edit'
      )
    ).toBe(false);
    expect(
      canChangeMessage(
        own,
        chat.ownerId,
        { ...chat, canSend: false },
        now,
        'edit'
      )
    ).toBe(false);
  });
});

const MB = 1024 * 1024;
const limits = {
  attachmentTypes: ['image/jpeg', 'video/mp4', 'application/pdf'],
  attachmentBytes: 32 * MB,
};

it('explains a refused file by type, then by size', () => {
  expect(
    attachmentProblem(
      { name: 'a.gif', type: 'image/gif', size: 1 },
      limits,
      'WhatsApp'
    )
  ).toBe("WhatsApp doesn't accept a.gif's file type.");
  expect(
    attachmentProblem(
      { name: 'b.mp4', type: 'video/mp4', size: 33 * MB },
      limits,
      'WhatsApp'
    )
  ).toBe("b.mp4 is larger than WhatsApp's 32 MB limit.");
  expect(
    attachmentProblem(
      { name: 'c.pdf', type: 'application/pdf', size: MB },
      limits,
      'WhatsApp'
    )
  ).toBeUndefined();
});

describe('a chat reached through a bot', () => {
  const bot = { ...chat, provider: 'telegram' as const, phone: undefined };
  it('says the bot is the author, and that only its owner writes', () => {
    expect(composerNote(bot)).toBe('Sending as your Telegram bot');
    expect(composerPlaceholder(bot)).toContain('as the bot');
    expect(
      composerNote(
        {
          ...bot,
          canSend: false,
          accessLevel: 'view',
          sendReason: 'no_account',
        },
        'Ana'
      )
    ).toBe('Only Ana can reply in this chat');
    expect(
      composerNote({
        ...bot,
        canSend: false,
        accessLevel: 'owner',
        sendReason: 'disconnected',
      })
    ).toBe('Connect your Telegram bot to reply');
  });
  it('measures text in the unit the service limits', () => {
    expect(tooLong('я'.repeat(6), { textBytes: 10 })).toBe(true);
    expect(tooLong('яя', { textBytes: 10, textChars: 1 })).toBe(true);
    expect(tooLong('яя', { textBytes: 10, textChars: 2 })).toBe(false);
  });
  it('sends text on its own when a file takes no caption that long', () => {
    expect(fitsCaption('long', {})).toBe(true);
    expect(fitsCaption('long', { captionChars: 3 })).toBe(false);
    expect(fitsCaption('a', { captionChars: 0 })).toBe(false);
  });
});

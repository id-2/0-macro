import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterEach, describe, expect, it } from 'vitest';
import {
  actionLine,
  actionTitle,
  fieldLabel,
  type KeptAction,
} from './action-words';

afterEach(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const name = (recipient: string) =>
  recipient === 'channel:c1' ? '#general' : recipient;

// The server writes the summary in the language its owner used back then.
const MESSAGE: KeptAction = {
  actionType: 'send_message',
  summary: 'Отправить сообщение (channel:c1): Lunch: today',
  details: { subject: 'Lunch: today' },
  recipients: ['channel:c1'],
};

it('says what was done in the owner’s language, with places by name', () => {
  setInterfaceLanguage('ru');
  expect(actionLine(MESSAGE, name)).toBe(
    'Писать сообщения и звонить · Кому: #general · Lunch: today'
  );
  setInterfaceLanguage('en');
  expect(actionLine(MESSAGE, name)).toBe(
    'Send messages and make calls · To: #general · Lunch: today'
  );
});

it.each([
  ['read', { special: 'open_page' }, 'Open a web page'],
  ['edit_workspace', { special: 'change_skill' }, 'Change a skill'],
  [null, { special: 'start_agent' }, 'Start or direct another agent'],
  ['edit_workspace', { subject: 'Plan' }, 'Change your own items'],
  // An action newer than this app is told of by its type.
  ['edit_workspace', { special: 'paint' }, 'Change your own items'],
  ['use_connected_app', { tool: 'a/b' }, 'Use connected apps: a/b'],
  [null, { tool: 'gmail/send' }, 'Use connected apps: gmail/send'],
  [null, {}, 'POST /unlisted'],
  [null, undefined, 'POST /unlisted'],
] as const)(
  'names %s with %j whatever its line says',
  (type, details, title) => {
    setInterfaceLanguage('en');
    const summary = 'POST /unlisted';
    expect(actionTitle({ actionType: type, summary, details })).toBe(title);
  }
);

it('names the website a page is on, not as somebody it reaches', () => {
  setInterfaceLanguage('en');
  expect(
    actionLine(
      {
        actionType: 'read',
        summary: 'Открыть веб-страницу (web:a.example)',
        details: { special: 'open_page' },
        recipients: ['web:a.example'],
      },
      name
    )
  ).toBe('Open a web page · Website: a.example');
});

it('says where, on what and with what a bot acts on a website', () => {
  setInterfaceLanguage('en');
  const step: KeptAction = {
    actionType: 'act_on_website',
    summary: 'Act on a website at web:a.example: fill textbox "City" = "Oslo"',
    details: { subject: 'fill textbox "City" = "Oslo"' },
    recipients: ['web:a.example'],
  };
  expect(actionLine(step, name)).toBe(
    'Act on a website · Website: a.example · fill textbox "City" = "Oslo"'
  );
  const fields = ['host', 'role', 'name', 'value'];
  expect(fields.map((field) => fieldLabel([field], { content: {} }))).toEqual([
    'Website',
    'Role',
    'Name',
    'Value',
  ]);
});

describe('fieldLabel', () => {
  it.each([
    ['en', 'Subject', 'Mailbox', 'Address'],
    ['ru', 'Тема', 'Почтовый ящик', 'Адрес'],
  ] as const)('puts the fields of a tool in %s words', (language, ...words) => {
    setInterfaceLanguage(language);
    const fields = ['subject', 'email_link_id', 'url'];
    expect(fields.map((field) => fieldLabel([field], { content: {} }))).toEqual(
      words
    );
  });

  it('reads a request’s body as what it says, and a tool’s as its text', () => {
    setInterfaceLanguage('en');
    const content = { method: 'POST', path: '/email/messages', body: {} };
    expect(fieldLabel(['body', 'message', 'subject'], { content })).toBe(
      'Message · Subject'
    );
    expect(fieldLabel(['body'], { content: { body: 'Hi' } })).toBe('Text');
  });

  it('keeps a connected app’s names, and any without words', () => {
    setInterfaceLanguage('ru');
    const app = { details: { tool: 'gmail/send' }, content: {} };
    expect(fieldLabel(['message', 'subject'], app)).toBe('message.subject');
    expect(fieldLabel(['toString'], { content: {} })).toBe('toString');
  });
});

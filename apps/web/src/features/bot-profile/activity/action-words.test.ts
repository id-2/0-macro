import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterEach, expect, it } from 'vitest';
import { actionLine, actionTitle, type KeptAction } from './action-words';

afterEach(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const name = (recipient: string) =>
  recipient === 'channel:c1' ? '#general' : recipient;

const MESSAGE: KeptAction = {
  actionType: 'send_message',
  summary: 'Send a message to channel:c1: Lunch',
  recipients: ['channel:c1'],
};

it('says what was done in the owner’s language, with places by name', () => {
  setInterfaceLanguage('ru');
  expect(actionLine(MESSAGE, name)).toBe(
    'Писать сообщения и звонить · Кому: #general · Lunch'
  );
  setInterfaceLanguage('en');
  expect(actionLine(MESSAGE, name)).toBe(
    'Send messages and make calls · To: #general · Lunch'
  );
});

it.each([
  ['read', 'Open a web page at web:a.example', 'Open a web page'],
  ['edit_workspace', 'Change a skill: Notes', 'Change a skill'],
  [null, 'Start or steer another agent', 'Start or direct another agent'],
  ['edit_workspace', 'Change your items: Plan', 'Change your own items'],
  [
    'use_connected_app',
    'Use linear__create_issue: Bug',
    'Use connected apps: linear__create_issue',
  ],
  [null, 'POST /unlisted', 'POST /unlisted'],
] as const)('names %s by its line %j', (actionType, summary, title) => {
  setInterfaceLanguage('en');
  expect(actionTitle({ actionType, summary })).toBe(title);
});

it('names the website a page is on, not as somebody it reaches', () => {
  setInterfaceLanguage('en');
  expect(
    actionLine(
      {
        actionType: 'read',
        summary: 'Open a web page at web:a.example',
        recipients: ['web:a.example'],
      },
      name
    )
  ).toBe('Open a web page · Website: a.example');
});

import { CODEX_BOT_PRINCIPAL_ID } from '@core/constant/codexAgent';
import {
  CURSOR_BOT_ID,
  CURSOR_BOT_PRINCIPAL_ID,
} from '@core/constant/cursorAgent';
import { ROX_AGENT_PRINCIPAL_ID } from '@core/constant/macroAgent';
import { ROX_CODER_PRINCIPAL_ID } from '@core/constant/macroCoder';
import { ROX_NEW_PRINCIPAL_ID } from '@core/constant/macroNew';
import { RoxMark } from '@core/component/RoxMark';
import CodexIcon from '@icon/wide-codex-ide.svg';
import CursorIcon from '@icon/wide-cursor-ide.svg';
import { cleanup, render } from '@solidjs/testing-library';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { firstPartyBotMark } from './firstPartyBotMark';
import { UserIcon } from './UserIcon';

vi.mock('@core/util/open-direct-message', () => ({
  useOpenDirectMessage: () => vi.fn(),
}));
const nameReads = vi.hoisted(() => ({
  parts: vi.fn(() => ({ firstName: '', lastName: '' })),
  full: vi.fn(() => undefined),
  initials: vi.fn(() => 'PN'),
}));
vi.mock('@core/user', () => ({
  getDisplayName: nameReads.full,
  getDisplayNameParts: nameReads.parts,
  getInitials: () => '?',
  getInitialsFromName: nameReads.initials,
  macroIdToEmail: (id: string) => id,
  tryRoxId: () => undefined,
  useIsConnectedSecondaryInbox: () => () => false,
}));
vi.mock('@core/signal/profilePicture', () => ({
  useProfilePictureUrl: () => [() => undefined],
}));

afterEach(cleanup);

describe('firstPartyBotMark', () => {
  it('gives both Rox bots and the coder the Rox logo', () => {
    for (const id of [
      ROX_AGENT_PRINCIPAL_ID,
      ROX_NEW_PRINCIPAL_ID,
      ROX_CODER_PRINCIPAL_ID,
    ]) {
      expect(firstPartyBotMark(id)).toEqual({
        Icon: RoxMark,
        tone: 'accent',
      });
    }
  });

  it('gives the partner agents their own marks', () => {
    expect(firstPartyBotMark(CURSOR_BOT_PRINCIPAL_ID)?.Icon).toBe(CursorIcon);
    expect(firstPartyBotMark(CURSOR_BOT_ID)?.Icon).toBe(CursorIcon);
    expect(firstPartyBotMark(CODEX_BOT_PRINCIPAL_ID)?.Icon).toBe(CodexIcon);
  });

  it('has no mark for team bots or people', () => {
    expect(
      firstPartyBotMark('bot|11111111-2222-3333-4444-555555555555')
    ).toBeUndefined();
    expect(firstPartyBotMark('macro|peter@rox.one')).toBeUndefined();
    expect(firstPartyBotMark(undefined)).toBeUndefined();
  });
});

it('uses supplied contact names without populating the global name store', () => {
  nameReads.parts.mockClear();
  nameReads.full.mockClear();
  const { container } = render(() => (
    <UserIcon
      id="macro|person@example.com"
      name="Person Name"
      suppressClick
      showTooltip={false}
    />
  ));
  expect(container.textContent).toContain('PN');
  expect(nameReads.initials).toHaveBeenCalledWith(
    'Person Name',
    expect.any(String)
  );
  expect(nameReads.parts).not.toHaveBeenCalled();
  expect(nameReads.full).not.toHaveBeenCalled();
});

describe('UserIcon for first-party bots', () => {
  const svgOf = (container: HTMLElement) => container.querySelector('svg');

  it('draws the Cursor mark for the Cursor bot rather than a robot', () => {
    const { container: cursor } = render(() => (
      <UserIcon id={CURSOR_BOT_PRINCIPAL_ID} />
    ));
    const { container: reference } = render(() => <CursorIcon />);
    expect(svgOf(cursor)?.innerHTML).toBe(svgOf(reference)?.innerHTML);
  });

  it('draws the Rox eye for the agent-session Rox bot', () => {
    const { container: macro } = render(() => (
      <UserIcon id={ROX_NEW_PRINCIPAL_ID} />
    ));
    expect(macro.querySelector('img')?.getAttribute('src')).toContain(
      'rox-mark.png'
    );
  });

  it('keeps the generic robot for a team bot without an avatar', () => {
    const { container: bot } = render(() => (
      <UserIcon id="bot|11111111-2222-3333-4444-555555555555" />
    ));
    const { container: reference } = render(() => <CursorIcon />);
    expect(svgOf(bot)).not.toBeNull();
    expect(svgOf(bot)?.innerHTML).not.toBe(svgOf(reference)?.innerHTML);
  });
});

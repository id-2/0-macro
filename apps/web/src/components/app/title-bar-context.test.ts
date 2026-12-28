import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { createTitleBarState } from './title-bar-context';

type TitleBarState = ReturnType<typeof createTitleBarState>;

/** Mounts a page that asks for the bare title bar; returns its unmount. */
function mountSignInPage(state: TitleBarState) {
  return createRoot((dispose) => {
    state.controlsHidden.hold();
    state.overPage.hold();
    return dispose;
  });
}

describe('createTitleBarState', () => {
  it('shows the controls again once the last sign-in page is gone', () => {
    const state = createTitleBarState();
    expect(state.controlsHidden.on()).toBe(false);
    expect(state.overPage.on()).toBe(false);

    const leaveWelcome = mountSignInPage(state);
    const leaveLogin = mountSignInPage(state);
    leaveWelcome();
    expect(state.controlsHidden.on()).toBe(true);
    expect(state.overPage.on()).toBe(true);

    leaveLogin();
    expect(state.controlsHidden.on()).toBe(false);
    expect(state.overPage.on()).toBe(false);
  });
});

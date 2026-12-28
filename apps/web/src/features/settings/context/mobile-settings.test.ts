import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import { resolveHubTarget } from '../variant-c/hub-config';
import { createMobileSettingsState } from './mobile-settings';

describe('the section shown in the phone settings sheet', () => {
  const setup = () =>
    createRoot((dispose) => {
      const settings = createMobileSettingsState();
      return {
        settings,
        shown: () =>
          resolveHubTarget(settings.page() ?? 'Account', settings.subTab()),
        dispose,
      };
    });

  it('opens the section a link names, also over an open sheet', () => {
    const { settings, shown, dispose } = setup();
    settings.openSettings('Email', undefined, 'accounts');
    settings.openSettings('Email', undefined, 'rox-mail');
    expect(shown()).toEqual({ hub: 'communications', subTab: 'rox-mail' });
    dispose();
  });

  it('forgets the section when a page is opened without one', () => {
    const { settings, shown, dispose } = setup();
    settings.selectPage('Email', 'rox-mail');
    settings.selectPage('Email');
    expect(shown().subTab).toBe('accounts');
    settings.selectPage('Email', 'rox-mail');
    settings.openSettings('Email');
    expect(shown().subTab).toBe('accounts');
    dispose();
  });
});

import { setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ExtensionsSettingsTab } from './extensions-settings-tab';
import { createFakeExtensionsService } from './tests/fake-source';

const mocks = vi.hoisted(() => ({
  service: null as ReturnType<typeof createFakeExtensionsService> | null,
  selectTab: vi.fn(),
}));

vi.mock('@core/mobile/isTouchDevice', () => ({ isTouchDevice: () => true }));
vi.mock('@core/constant/SettingsState', () => ({
  useSettingsState: () => ({ selectTab: mocks.selectTab }),
}));
vi.mock('@core/util/platform', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  getPlatform: () => 'web',
}));
vi.mock('@queries/extensions/client', () => ({ extensionsClient: {} }));
vi.mock('./queries/source', () => ({
  createExtensionsSource: () => mocks.service!.source,
}));

beforeEach(() => {
  mocks.service = createFakeExtensionsService();
  setInterfaceLanguage('en');
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    }
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('ExtensionsSettingsTab on touch devices outside SplitPanel', () => {
  it('renders cleanly inside MobileSettingsSheet without SplitPanel, exposes main/h1, clears search on Escape, and navigates card/Back', async () => {
    render(() => <ExtensionsSettingsTab />);

    expect(screen.getByRole('main')).toBeTruthy();
    expect(
      screen.getByRole('heading', { level: 1, name: 'Extensions' })
    ).toBeTruthy();

    const searchBox = screen.getByRole('searchbox', {
      name: 'Search extensions',
    });
    fireEvent.input(searchBox, { target: { value: 'граф' } });
    await waitFor(() =>
      expect(screen.getAllByTestId('extension-tile')).toHaveLength(1)
    );

    fireEvent.keyDown(searchBox, { key: 'Escape' });
    await waitFor(() =>
      expect(screen.getAllByTestId('extension-tile')).toHaveLength(2)
    );

    const tileLink = screen.getByRole('link', { name: 'Agent Graph' });
    fireEvent.click(tileLink);

    const cardHeading = await screen.findByRole('heading', {
      level: 1,
      name: 'Agent Graph',
    });
    expect(cardHeading.tabIndex).toBe(-1);
    await waitFor(() => expect(document.activeElement).toBe(cardHeading));

    const backButton = screen.getByRole('button', { name: 'Back' });
    fireEvent.click(backButton);

    await waitFor(() =>
      expect(
        screen.getByRole('heading', { level: 1, name: 'Extensions' })
      ).toBeTruthy()
    );
  });
});

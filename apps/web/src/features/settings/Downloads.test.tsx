import {
  DEFAULT_LANGUAGE,
  Language,
  setInterfaceLanguage,
} from '@app/lib/i18n';
import { render, screen } from '@solidjs/testing-library';
import { afterAll, beforeAll, beforeEach, expect, it, vi } from 'vitest';

const open = vi.hoisted(() => ({
  installers: [] as string[],
  phoneApps: [] as string[],
  mcp: false,
  roxd: false,
}));
vi.mock('@core/constant/availability', () => ({ OPEN: open }));
vi.mock('@app/lib/analytics/analytics-context', () => ({
  useAnalytics: () => ({ track: () => {} }),
}));
vi.mock('@core/util/useCopyLink', () => ({ useCopyLink: () => () => {} }));

import { Downloads } from './Downloads';

beforeAll(() => setInterfaceLanguage(Language.en));
afterAll(() => setInterfaceLanguage(DEFAULT_LANGUAGE));
beforeEach(() => {
  open.installers = [];
  open.phoneApps = [];
});

it('marks both apps as coming soon and links nowhere while all is closed', () => {
  render(() => <Downloads />);
  expect(screen.getAllByText('Coming soon')).toHaveLength(2);
  expect(screen.queryAllByRole('link')).toHaveLength(0);
  expect(screen.queryByRole('img')).toBeNull();
  expect(screen.queryByRole('button', { name: /Copy/ })).toBeNull();
});

it('offers the Mac installer alone once only it is published', () => {
  open.installers = ['/download/mac'];
  render(() => <Downloads />);
  const links = screen.getAllByRole('link');
  expect(links.map((link) => link.getAttribute('href'))).toEqual([
    'https://rox.one/download/mac',
  ]);
  expect(
    screen.getByText(
      'Requires macOS 14 (Sonoma) or later on a Mac with Apple silicon.'
    )
  ).toBeTruthy();
  expect(screen.getAllByText('Coming soon')).toHaveLength(1);
});

it('shows the code of a store that lists Rox', () => {
  open.phoneApps = ['android'];
  render(() => <Downloads />);
  expect(
    screen.getByRole('img', { name: 'Get Rox on Google Play' })
  ).toBeTruthy();
  expect(screen.queryByRole('tab')).toBeNull();
});

it('never links to a store without a listing of its own', () => {
  open.phoneApps = ['ios'];
  render(() => <Downloads />);
  expect(screen.queryByRole('img')).toBeNull();
  expect(screen.getAllByText('Coming soon')).toHaveLength(2);
});

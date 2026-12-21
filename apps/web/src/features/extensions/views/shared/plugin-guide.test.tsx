import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import type { JSX, ParentProps } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import { PluginGuide } from './plugin-guide';

vi.mock('@app/lib/i18n', () => ({ t: (key: string) => key }));
vi.mock('@ui', () => ({
  Button: (
    props: ParentProps<{
      onClick: JSX.EventHandler<HTMLButtonElement, MouseEvent>;
    }>
  ) => (
    <button type="button" onClick={props.onClick}>
      {props.children}
    </button>
  ),
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it('opens the catalog package card and copies a machine-readable report for the same scenario', async () => {
  const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue(undefined);
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  const open = vi.fn();
  render(() => <PluginGuide onOpenPackage={open} />);
  expect(screen.getByText('handler_missing')).toBeTruthy();
  fireEvent.click(
    screen.getByRole('button', { name: 'extensions.guideOpenPackage' })
  );
  fireEvent.click(
    screen.getByRole('button', { name: 'extensions.guideCopyForAgent' })
  );
  await waitFor(() =>
    expect(screen.getByRole('status').textContent).toBe('extensions.guideCopied')
  );
  const report = JSON.parse(writeText.mock.calls[0]![0]);
  expect(open).toHaveBeenCalledExactlyOnceWith(report.scenario.packageId);
  expect(report.scenario.packageId).toBe('rox.chat-styling');
  expect(report.scenario.contributionId).toBe('style-preview');
});

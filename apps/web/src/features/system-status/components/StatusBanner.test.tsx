/** @vitest-environment jsdom */
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import userEvent from '@testing-library/user-event';
import { createSignal, Show } from 'solid-js';
import { afterAll, afterEach, beforeAll, expect, it } from 'vitest';
import { StatusBanner } from './StatusBanner';

afterEach(cleanup);

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

it('leaves the keyboard where it was when the banner is dismissed', async () => {
  const user = userEvent.setup();
  const [open, setOpen] = createSignal(true);
  render(() => (
    <>
      <Show when={open()}>
        <StatusBanner
          level="degraded"
          message="Search is slow"
          onDismiss={() => setOpen(false)}
        />
      </Show>
      <input aria-label="Search" />
    </>
  ));
  const field = screen.getByRole('textbox', { name: 'Search' });
  field.focus();

  await user.click(screen.getByRole('button', { name: 'Dismiss' }));
  expect(screen.queryByText('Search is slow')).toBeNull();
  expect(document.activeElement).toBe(field);
});

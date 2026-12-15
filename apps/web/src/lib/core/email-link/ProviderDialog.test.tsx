/** @vitest-environment jsdom */
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { Telemetry } from '@rox-one/observability';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { ImperativeDialogHost } from '@ui';
import { createRoot, getOwner } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  expect,
  it,
  vi,
} from 'vitest';
import {
  EmailProviderSelectionDialog,
  selectEmailProvider,
} from './ProviderDialog';

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const providers = vi.hoisted(() => vi.fn());
const cached = vi.hoisted(() => vi.fn());
vi.mock('@queries/auth/outlook-link', () => ({
  fetchEmailConnectionProviders: providers,
  cachedEmailConnectionProviders: cached,
}));
beforeEach(() => {
  vi.stubGlobal('scrollTo', vi.fn());
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
});
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('opens immediately and retries provider discovery without silently choosing Gmail', async () => {
  const pending = Promise.withResolvers<{ outlook: boolean; imap: boolean }>();
  providers
    .mockReturnValueOnce(pending.promise)
    .mockResolvedValueOnce({ outlook: false, imap: true });
  const selected = vi.fn();
  render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly
      onSelect={selected}
    />
  ));
  expect(screen.getByRole('status').textContent).toContain(
    'Loading email providers'
  );
  expect(screen.queryByRole('button', { name: 'Gmail' })).toBeNull();
  pending.reject(new Error('availability unavailable'));
  expect((await screen.findByRole('alert')).textContent).toContain(
    'Could not load email providers'
  );
  expect(selected).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  fireEvent.click(await screen.findByRole('button', { name: /^Other/ }));
  expect(selected).toHaveBeenCalledExactlyOnceWith('IMAP');
  expect(providers).toHaveBeenCalledTimes(2);
});

it('keeps IMAP hidden when connecting a calendar even when enrollment is enabled', async () => {
  providers.mockResolvedValue({ outlook: true, imap: true });
  render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly={false}
      onSelect={() => {}}
    />
  ));
  await screen.findByRole('button', { name: /Outlook/ });
  expect(screen.queryByRole('button', { name: /^Other/ })).toBeNull();
});

it('keeps the provider chooser open instead of auto-selecting a single available provider', async () => {
  providers.mockResolvedValue({ gmail: true, outlook: false, imap: false });
  const selected = vi.fn();
  render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly={false}
      onSelect={selected}
    />
  ));
  const gmailButton = await screen.findByRole('button', { name: /Gmail/ });
  const outlookButton = screen.getByRole('button', { name: /Outlook/ });
  expect(outlookButton.hasAttribute('disabled')).toBe(true);
  expect(outlookButton.textContent).toContain('Soon');
  expect(selected).not.toHaveBeenCalled();

  fireEvent.click(gmailButton);
  expect(selected).toHaveBeenCalledExactlyOnceWith('GMAIL');
});

it('waits for a successful retry and lets the user choose Gmail explicitly', async () => {
  providers
    .mockRejectedValueOnce(new Error('availability unavailable'))
    .mockResolvedValueOnce({ gmail: true, outlook: false, imap: false });
  const selected = vi.fn();
  render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly
      onSelect={selected}
    />
  ));
  await screen.findByRole('alert');
  expect(selected).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  const gmailButton = await screen.findByRole('button', { name: /Gmail/ });
  expect(selected).not.toHaveBeenCalled();
  fireEvent.click(gmailButton);
  expect(selected).toHaveBeenCalledExactlyOnceWith('GMAIL');
});

it.each([
  { action: 'choose', reason: 'completed', selected: 'IMAP' },
  { action: 'cancel', reason: 'dismissed', selected: undefined },
  { action: 'dispose', reason: 'owner-disposed', selected: undefined },
])(
  'records why the provider chooser closes: $reason',
  async ({ action, reason, selected }) => {
    providers.mockResolvedValue({ gmail: true, outlook: true, imap: true });
    const span = Telemetry.span('test.dialog-close');
    const attribute = vi.spyOn(span, 'setAttr');
    const ended = vi.spyOn(span, 'end');
    vi.spyOn(Telemetry, 'span').mockReturnValue(span);
    render(() => <ImperativeDialogHost />);
    const owner = createRoot((dispose) => ({ owner: getOwner(), dispose }));
    const selection = selectEmailProvider(owner.owner);
    const imap = await screen.findByRole('button', {
      name: /^Other/,
    });
    if (action === 'choose') fireEvent.click(imap);
    else if (action === 'cancel')
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    else owner.dispose();
    expect(await selection).toBe(selected);
    expect(attribute).toHaveBeenCalledWith('dialog.close_reason', reason);
    expect(ended).toHaveBeenCalled();
    owner.dispose();
  }
);

it('shows the last read at once and starts a provider only after a fresh read still offers it', async () => {
  cached.mockReturnValue({ gmail: true, outlook: true, imap: true });
  const first = Promise.withResolvers<{ outlook: boolean; imap: boolean }>();
  const second = Promise.withResolvers<{ outlook: boolean; imap: boolean }>();
  providers
    .mockReturnValueOnce(first.promise)
    .mockReturnValueOnce(second.promise);
  const selected = vi.fn();
  const opened = render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly
      onSelect={selected}
    />
  ));
  expect(screen.queryByRole('status')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: /^Other/ }));
  expect(selected).not.toHaveBeenCalled();
  first.resolve({ outlook: true, imap: true });
  await vi.waitFor(() =>
    expect(selected).toHaveBeenCalledExactlyOnceWith('IMAP')
  );
  opened.unmount();

  selected.mockClear();
  render(() => (
    <EmailProviderSelectionDialog
      open
      onOpenChange={() => {}}
      mailOnly
      onSelect={selected}
    />
  ));
  fireEvent.click(screen.getByRole('button', { name: /^Other/ }));
  second.resolve({ outlook: true, imap: false });
  await vi.waitFor(() =>
    expect(screen.queryByRole('button', { name: /^Other/ })).toBeNull()
  );
  expect(selected).not.toHaveBeenCalled();
});

/**
 * @vitest-environment jsdom
 */
import { setInterfaceLanguage } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import {
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest';
import {
  type LocalPortEntry,
  LocalPortsPopover,
  resolveLocalPortUrl,
} from './LocalPortsPopover';

// These assert the English copy.
beforeAll(() => setInterfaceLanguage('en'));

beforeEach(() => {
  vi.stubGlobal('scrollTo', vi.fn());
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('resolveLocalPortUrl', () => {
  it('resolves valid local ports and rejects unsafe URL schemes', () => {
    expect(resolveLocalPortUrl({ port: 3000, process: 'vite' })).toBe(
      'http://127.0.0.1:3000'
    );
    expect(
      resolveLocalPortUrl({ port: 8443, process: 'caddy', protocol: 'https' })
    ).toBe('https://127.0.0.1:8443');
    expect(
      resolveLocalPortUrl({
        port: 3000,
        process: 'bad',
        url: 'javascript:alert(1)',
      })
    ).toBeUndefined();
    expect(
      resolveLocalPortUrl({ port: 70000, process: 'invalid' })
    ).toBeUndefined();
  });
});

describe('LocalPortsPopover', () => {
  it('shows an unavailable state when no host port source is provided', async () => {
    render(() => <LocalPortsPopover />);
    fireEvent.click(screen.getByRole('button', { name: 'Local ports' }));
    const popover = await screen.findByRole('dialog');
    expect(popover.getAttribute('data-ports-state')).toBe('unavailable');
    expect(
      popover.querySelector('[data-local-ports-unavailable]')
    ).not.toBeNull();
  });

  it('shows an empty state when the port source returns no listening ports', async () => {
    const list = vi.fn(async (): Promise<readonly LocalPortEntry[]> => []);
    render(() => <LocalPortsPopover source={{ list }} />);
    fireEvent.click(screen.getByRole('button', { name: 'Local ports' }));
    await waitFor(() => {
      const popover = screen.getByRole('dialog');
      expect(popover.getAttribute('data-ports-state')).toBe('empty');
    });
    expect(list).toHaveBeenCalledOnce();
  });

  it('lists ports, supports copy/open, and confirms before killing a process', async () => {
    const entries: LocalPortEntry[] = [
      { port: 5173, process: 'vite', pid: 4321 },
      { port: 3000, process: 'node', pid: 1234 },
    ];
    const list = vi.fn(async () => entries);
    const kill = vi.fn(async () => {});
    const onOpenUrl = vi.fn();
    const onCopyUrl = vi.fn(async () => true);

    render(() => (
      <LocalPortsPopover
        source={{ list, kill }}
        onOpenUrl={onOpenUrl}
        onCopyUrl={onCopyUrl}
      />
    ));

    fireEvent.click(screen.getByRole('button', { name: 'Local ports' }));
    await waitFor(() => {
      expect(
        document.querySelector('[data-local-port-row="3000"]')
      ).not.toBeNull();
    });

    const rows = [...document.querySelectorAll('[data-local-port-row]')].map(
      (node) => node.getAttribute('data-local-port-row')
    );
    expect(rows).toEqual(['3000', '5173']);

    fireEvent.click(
      screen.getByRole('button', { name: 'Copy URL for port 3000' })
    );
    await waitFor(() => {
      expect(onCopyUrl).toHaveBeenCalledWith('http://127.0.0.1:3000', {
        port: 3000,
        process: 'node',
        pid: 1234,
      });
    });

    fireEvent.click(screen.getByRole('button', { name: 'Open port 5173' }));
    expect(onOpenUrl).toHaveBeenCalledWith('http://127.0.0.1:5173', {
      port: 5173,
      process: 'vite',
      pid: 4321,
    });

    fireEvent.click(
      screen.getByRole('button', { name: 'Stop process on port 3000' })
    );
    expect(kill).not.toHaveBeenCalled();

    const confirmButton = await screen.findByRole('button', {
      name: 'Stop process',
    });
    fireEvent.click(confirmButton);
    await waitFor(() => {
      expect(kill).toHaveBeenCalledExactlyOnceWith({
        port: 3000,
        process: 'node',
        pid: 1234,
      });
    });
    await waitFor(() => {
      expect(document.querySelector('[data-local-port-row="3000"]')).toBeNull();
    });
  });

  it('reports load failures without throwing', async () => {
    const list = vi.fn(async () => {
      throw new Error('permission denied');
    });
    render(() => <LocalPortsPopover source={{ list }} />);
    fireEvent.click(screen.getByRole('button', { name: 'Local ports' }));
    await waitFor(() => {
      expect(screen.getByRole('alert')).not.toBeNull();
    });
    expect(screen.getByRole('dialog').getAttribute('data-ports-state')).toBe(
      'error'
    );
  });
});

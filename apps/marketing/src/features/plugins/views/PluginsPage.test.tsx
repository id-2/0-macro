import { createMemoryHistory, MemoryRouter, Route } from '@solidjs/router';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from '../core/catalog';
import published from '../data/catalog.json';
import PluginsPage from './PluginsPage';

const { packages } = published as Catalog;
const total = `${packages.length} `;

function open(path: string) {
  const history = createMemoryHistory();
  history.set({ value: path });
  render(() => (
    <MemoryRouter history={history}>
      <Route path="/plugins/:package?" component={PluginsPage} />
    </MemoryRouter>
  ));
  return history;
}
const status = () => screen.getByRole('status').textContent;
const robots = () =>
  document.querySelector('meta[name="robots"]')?.getAttribute('content');

beforeEach(() => {
  document.head.replaceChildren();
  // The router scrolls the window, which jsdom does not implement.
  vi.stubGlobal('scrollTo', () => {});
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('PluginsPage', () => {
  it('lists every package once and stays out of search results', async () => {
    open('/plugins');
    await screen.findByRole('heading', { level: 1 });
    expect(status()).toContain(total);
    expect(document.querySelectorAll('.plugins-cards a')).toHaveLength(
      packages.length
    );
    expect(document.querySelectorAll('.plugins-ticks i')).toHaveLength(
      packages.length
    );
    expect(robots()).toContain('noindex');
  });

  it('keeps the filter in the address', async () => {
    const history = open('/plugins?type=bot');
    const search = await screen.findByRole('searchbox');
    const bots = packages.filter((item) => item.group === 'bots').length;
    expect(status()).toContain(`${bots} `);
    fireEvent.input(search, { target: { value: 'rox.bots.trip-folder' } });
    await waitFor(() => expect(status()).toBe('1 пакет'));
    expect(history.get()).toBe('/plugins?q=rox.bots.trip-folder&type=bot');
  });

  it('offers a way back when nothing matches', async () => {
    const history = open('/plugins?q=rox.bots.trip-folder&group=dev');
    expect(
      await screen.findByText('В других группах есть 1 пакет.')
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole('button', { name: 'Показать весь каталог' })
    );
    await waitFor(() => expect(status()).toContain(total));
    expect(history.get()).toBe('/plugins');
    expect(document.activeElement).toBe(screen.getByRole('searchbox'));
  });

  it('opens a package and returns to the same filter', async () => {
    const history = open('/plugins?q=rox.bots.trip-folder');
    const card = await waitFor(() => {
      const link = document.querySelector('.plugins-cards a');
      expect(link).toBeTruthy();
      return link as HTMLAnchorElement;
    });
    fireEvent.click(card);
    await screen.findByText('Что делает');
    expect(history.get()).toBe('/plugins/rox-bots-trip-folder');
    expect(document.title).toContain('Расширения Rox');
    expect(robots()).toContain('noindex');
    fireEvent.click(screen.getByRole('link', { name: '← Каталог' }));
    await screen.findByRole('searchbox');
    expect(history.get()).toBe('/plugins?q=rox.bots.trip-folder');
  });

  it('returns to the place in the list', async () => {
    const root = document.createElement('div');
    root.id = 'app-scroll-root';
    root.scrollTo = (options) => {
      root.scrollTop = (options as ScrollToOptions).top ?? 0;
    };
    document.body.append(root);
    open('/plugins');
    await screen.findByRole('searchbox');
    root.scrollTop = 1234;
    fireEvent.click(document.querySelector('.plugins-cards a')!);
    const back = await screen.findByRole('link', { name: '← Каталог' });
    root.scrollTop = 0;
    fireEvent.click(back);
    await waitFor(() => expect(root.scrollTop).toBe(1234));
    expect(document.activeElement).toBe(
      document.querySelector('.plugins-cards a')
    );
    root.remove();
  });

  it('says so when there is no such package', async () => {
    open('/plugins/rox-nothing');
    expect(
      await screen.findByRole('heading', { name: 'Такого пакета нет' })
    ).toBeTruthy();
    expect(document.title).toContain('не найден');
  });
});

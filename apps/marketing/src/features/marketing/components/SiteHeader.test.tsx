import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { PRODUCT_GROUPS, RESOURCE_LINKS } from '../core/site-links';
import { SiteHeader } from './SiteHeader';

vi.mock('./DemoBookingDialog', () => ({ DemoBookingDialog: () => null }));

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal('matchMedia', () =>
    Object.assign(new EventTarget(), { matches: false })
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const menuButton = (name: string) => screen.getByRole('button', { name });

it('opens one menu at a time and returns focus on Escape', () => {
  render(() => <SiteHeader />);
  const products = menuButton('Продукт');
  const resources = menuButton('Ресурсы');
  expect(products.getAttribute('aria-expanded')).toBe('false');
  expect(screen.queryByRole('link', { name: /^Почта/ })).toBeNull();

  fireEvent.click(products);
  const links = PRODUCT_GROUPS.flatMap((group) => group.items);
  for (const item of links)
    if (item.href)
      expect(
        screen
          .getByRole('link', { name: `${item.title} ${item.description}` })
          .getAttribute('href')
      ).toBe(item.href);
    else expect(screen.getByText(item.title).closest('a')).toBeNull();

  fireEvent.click(resources);
  expect(products.getAttribute('aria-expanded')).toBe('false');
  expect(resources.getAttribute('aria-expanded')).toBe('true');

  fireEvent.keyDown(resources, { key: 'Escape' });
  expect(resources.getAttribute('aria-expanded')).toBe('false');
  expect(document.activeElement).toBe(resources);
});

it('shows an entry without an address as coming soon, not as a link', () => {
  render(() => <SiteHeader />);
  fireEvent.click(menuButton('Ресурсы'));
  const planned = RESOURCE_LINKS.filter((link) => !link.href);
  expect(planned.length).toBeGreaterThan(0);
  for (const link of planned) {
    expect(screen.getByText(link.title).closest('a')).toBeNull();
    expect(
      within(screen.getByText(link.title)).getByText('Скоро')
    ).toBeTruthy();
  }
});

it('closes an open menu on a press outside the header', () => {
  render(() => <SiteHeader />);
  fireEvent.click(menuButton('Продукт'));
  fireEvent.pointerDown(document.body);
  expect(menuButton('Продукт').getAttribute('aria-expanded')).toBe('false');
});

it('closes an open menu when keyboard focus leaves the header', () => {
  render(() => (
    <>
      <SiteHeader />
      <button type="button">Дальше по странице</button>
    </>
  ));
  const products = menuButton('Продукт');
  fireEvent.click(products);
  products.focus();
  menuButton('Ресурсы').focus();
  expect(products.getAttribute('aria-expanded')).toBe('true');
  menuButton('Дальше по странице').focus();
  expect(products.getAttribute('aria-expanded')).toBe('false');
});

it('marks the section of the current page, not only the exact address', () => {
  render(() => <SiteHeader currentPath="/docs/product/email" />);
  const current = screen.getAllByRole('link', { current: 'page' });
  expect(current.map((link) => link.getAttribute('href'))).toEqual(['/docs']);
});

it('opens and closes the phone menu and returns focus to its button', () => {
  render(() => <SiteHeader />);
  const burger = menuButton('Открыть меню');
  fireEvent.click(burger);
  expect(burger.getAttribute('aria-expanded')).toBe('true');
  expect(burger.getAttribute('aria-label')).toBe('Закрыть меню');
  fireEvent.keyDown(burger, { key: 'Escape' });
  expect(burger.getAttribute('aria-expanded')).toBe('false');
  expect(document.activeElement).toBe(burger);
});

it.each(['metaKey', 'ctrlKey'])(
  'opens search with %s and K, and walks its results',
  async (modifier) => {
    render(() => <SiteHeader />);
    const opener = menuButton('Ресурсы');
    opener.focus();
    const press = {
      key: 'k',
      code: 'KeyK',
      [modifier]: true,
      bubbles: true,
      cancelable: true,
    };
    const event = new KeyboardEvent('keydown', press);
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);

    const search = await screen.findByRole('searchbox');
    window.dispatchEvent(new KeyboardEvent('keydown', press));
    expect(screen.getAllByRole('searchbox')).toHaveLength(1);
    fireEvent.focus(search);
    fireEvent.input(search, { target: { value: 'календрь' } });
    await screen.findByRole('link', { name: 'Календарь Продукт' });
    fireEvent.keyDown(search, { key: 'ArrowDown' });
    expect(document.activeElement?.getAttribute('href')).toBe('/calendar');
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowUp' });
    expect(document.activeElement).toBe(search);

    // The first Escape clears the text, the next one closes the dialog.
    fireEvent.keyDown(search, { key: 'Escape' });
    expect(search).toHaveProperty('value', '');
    fireEvent.keyDown(search, { key: 'Escape' });
    expect(screen.queryByRole('searchbox')).toBeNull();
    await vi.waitFor(() => expect(document.activeElement).toBe(opener));
  }
);

it('finds a guide by its English text and by its Russian title', async () => {
  render(() => <SiteHeader />);
  fireEvent.click(menuButton('Поиск по сайту'));
  const search = await screen.findByRole('searchbox');
  fireEvent.focus(search);
  for (const value of ['подключение по mcp', 'mcp server']) {
    fireEvent.input(search, { target: { value } });
    const results = await screen.findAllByRole('link', { name: /MCP/ });
    expect(results.map((link) => link.getAttribute('href'))).toContain(
      '/docs/AI/mcp/overview'
    );
  }
});

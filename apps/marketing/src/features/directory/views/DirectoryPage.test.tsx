import { createMemoryHistory, MemoryRouter, Route } from '@solidjs/router';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { PRODUCT_GROUPS } from '../core/products';
import DirectoryPage from './DirectoryPage';

beforeEach(async () => {
  document.head.replaceChildren();
  const history = createMemoryHistory();
  history.set({ value: '/directory' });
  render(() => (
    <MemoryRouter history={history}>
      <Route path="/directory" component={DirectoryPage} />
    </MemoryRouter>
  ));
  await screen.findByRole('heading', { level: 1 });
});
afterEach(cleanup);

describe('DirectoryPage', () => {
  it('describes every product with its state', () => {
    const products = PRODUCT_GROUPS.flatMap((group) => group.products);
    expect(products).toHaveLength(6);
    for (const { name, address } of products) {
      expect(screen.getByRole('heading', { level: 3, name })).toBeTruthy();
      expect(screen.getByText(address)).toBeTruthy();
    }
    expect(screen.getAllByText(/^(Скоро|В планах)$/)).toHaveLength(6);
  });

  it('links only to what opens and stays out of search results', () => {
    expect(
      screen.getAllByRole('link').map((link) => link.getAttribute('href'))
    ).toEqual(['/plugins']);
    expect(
      document.querySelector('meta[name="robots"]')?.getAttribute('content')
    ).toContain('noindex');
  });
});

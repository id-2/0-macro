import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ActiveFilters } from './ActiveFilters';

function setup(ids: string[], count = { value: 3, hasMore: false }) {
  const [active, setActive] = createSignal(ids);
  const onClear = vi.fn(() => setActive([]));
  render(() => (
    <ActiveFilters
      filters={active().map((id) => ({
        id,
        label: id,
        values: ['one', 'two'],
        onRemove: () => setActive((all) => all.filter((other) => other !== id)),
      }))}
      count={count}
      onClear={onClear}
    />
  ));
  return { active, onClear };
}

afterEach(cleanup);

const removeButtons = () =>
  Array.from(document.querySelectorAll<HTMLElement>('[data-remove]'));

describe('ActiveFilters', () => {
  it('names each condition with its values and the number of results', () => {
    setup(['Status', 'Priority']);
    expect(screen.getByText('Status: one, two')).toBeTruthy();
    expect(screen.getByText('Priority: one, two')).toBeTruthy();
    expect(screen.getByRole('status').textContent).toContain('3');
  });

  it('removes one condition and keeps the keyboard on the next one', async () => {
    const { active } = setup(['Status', 'Priority', 'Tags']);
    removeButtons()[1].focus();
    fireEvent.click(removeButtons()[1]);
    await Promise.resolve();
    expect(active()).toEqual(['Status', 'Tags']);
    expect(document.activeElement).toBe(removeButtons()[1]);
  });

  it('offers to clear all only when there are several', () => {
    const { active, onClear } = setup(['Status', 'Priority']);
    const clear = screen
      .getAllByRole('button')
      .find((button) => !button.hasAttribute('data-remove'));
    if (!clear) throw new Error('No clear button');
    fireEvent.click(clear);
    expect(onClear).toHaveBeenCalledOnce();
    expect(active()).toEqual([]);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('renders nothing for an unfiltered list', () => {
    setup([]);
    expect(screen.queryByRole('status')).toBeNull();
  });
});

import { describe, expect, it } from 'vitest';
import {
  isNameTaken,
  savedTitle,
  stateSavedOver,
  type WorkspaceLayoutState,
} from './workspace-layout';

const state = (activeTab: number, ...urls: string[]): WorkspaceLayoutState => ({
  activeTab,
  tabs: urls.map((url) => ({ url, paneCount: 1, sizes: [] })),
});

describe('saving over a layout', () => {
  const saved = state(1, '/drive', '/mail', '/tasks');

  it('replaces every tab from a window with tabs', () => {
    const current = state(0, '/home');
    expect(stateSavedOver(saved, current, true)).toEqual(current);
  });

  it('replaces only the shown tab from a window without tabs', () => {
    const next = stateSavedOver(saved, state(0, '/home'), false);
    expect(next).toEqual(state(1, '/drive', '/home', '/tasks'));
  });
});

describe('layout names', () => {
  const layouts = [{ id: 'a', name: 'Исследования', state: state(0, '/home') }];

  it('match without regard to case or outer spaces', () => {
    expect(isNameTaken(layouts, ' исследования ')).toBe(true);
    expect(isNameTaken(layouts, 'Research')).toBe(false);
  });

  it('may be kept by the layout that has them', () => {
    expect(isNameTaken(layouts, 'Исследования', 'a')).toBe(false);
  });
});

it('cuts a long tab title without splitting a character', () => {
  expect(savedTitle('📄'.repeat(501))).toBe('📄'.repeat(500));
  expect(savedTitle(undefined)).toBeUndefined();
});

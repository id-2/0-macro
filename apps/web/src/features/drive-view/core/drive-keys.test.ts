import { describe, expect, it } from 'vitest';
import { isActionsMenuKey, isPlainLetter } from './drive-keys';

const press = (key: string, code: string, modifiers = {}) => ({
  key,
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...modifiers,
});

describe('isPlainLetter', () => {
  it('matches the typed letter, shifted or not', () => {
    expect(isPlainLetter(press('s', 'KeyS'), 's')).toBe(true);
    expect(isPlainLetter(press('X', 'KeyX', { shiftKey: true }), 'x')).toBe(
      true
    );
  });

  it('matches the physical key on a layout with another script', () => {
    expect(isPlainLetter(press('ы', 'KeyS'), 's')).toBe(true);
    expect(isPlainLetter(press('о', 'KeyJ'), 'j')).toBe(true);
  });

  it('follows the typed letter on another Latin layout', () => {
    expect(isPlainLetter(press('o', 'KeyS'), 's')).toBe(false);
  });

  it('leaves Ctrl, Cmd, and Alt combinations alone', () => {
    expect(isPlainLetter(press('s', 'KeyS', { ctrlKey: true }), 's')).toBe(
      false
    );
    expect(isPlainLetter(press('s', 'KeyS', { metaKey: true }), 's')).toBe(
      false
    );
    expect(isPlainLetter(press('s', 'KeyS', { altKey: true }), 's')).toBe(
      false
    );
  });
});

describe('isActionsMenuKey', () => {
  it('takes the Menu key and Shift+F10 only', () => {
    expect(isActionsMenuKey(press('ContextMenu', 'ContextMenu'))).toBe(true);
    expect(isActionsMenuKey(press('F10', 'F10', { shiftKey: true }))).toBe(
      true
    );
    expect(isActionsMenuKey(press('F10', 'F10'))).toBe(false);
  });
});

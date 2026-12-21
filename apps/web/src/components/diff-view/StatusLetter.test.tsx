import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, expect, it, vi } from 'vitest';
import { StatusLetter } from './StatusLetter';

vi.mock('@ui', () => ({
  cn: (...classes: Array<string | false | undefined>) =>
    classes.filter(Boolean).join(' '),
}));

afterEach(() => {
  cleanup();
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

it('updates the accessible diff status label when the interface language changes', () => {
  render(() => <StatusLetter kind="added" />);

  expect(screen.getByLabelText('Добавлен').getAttribute('title')).toBe('Добавлен');

  setInterfaceLanguage('en');
  expect(screen.getByLabelText('Added').getAttribute('title')).toBe('Added');
});

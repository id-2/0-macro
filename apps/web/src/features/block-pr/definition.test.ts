import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterEach, expect, it } from 'vitest';
import { definition } from './definition';

afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

it('uses the current interface language for the PR block description', () => {
  setInterfaceLanguage('ru');
  expect(definition.description).toBe('Просмотр запроса на слияние в GitHub');

  setInterfaceLanguage('en');
  expect(definition.description).toBe('View a GitHub pull request');
});

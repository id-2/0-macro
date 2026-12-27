import { setInterfaceLanguage } from '@app/lib/i18n';
import { beforeEach, describe, expect, it } from 'vitest';
import { TEST_CATALOG } from '../tests/catalog';
import { localizeCatalogEntry } from './catalog-text';
import { templateChain } from './routine-templates';

const inbox = TEST_CATALOG.find((entry) => entry.key === 'inbox')!;

describe('localizeCatalogEntry', () => {
  beforeEach(() => setInterfaceLanguage('ru'));

  it('shows a catalog routine in Russian, still marked as AI’s work', () => {
    const entry = localizeCatalogEntry(inbox);
    expect(entry.title).toMatch(/[а-яё]/i);
    expect(entry.title).not.toContain('routineCatalog');
    expect(entry.description).toMatch(/[а-яё]/i);
    expect(entry.instructions).toMatch(/[а-яё]/i);
    expect(templateChain(entry).actionAi).toBe(templateChain(inbox).actionAi);
  });

  it('keeps what runs: its trigger, code and knob values', () => {
    const entry = localizeCatalogEntry(inbox);
    expect(entry.trigger).toEqual(inbox.trigger);
    if (inbox.code?.type !== 'code' || entry.code?.type !== 'code') return;
    expect(entry.code.source).toBe(inbox.code.source);
    expect(entry.code.knobs?.map(({ label: _, ...knob }) => knob)).toEqual(
      inbox.code.knobs?.map(({ label: _, ...knob }) => knob)
    );
  });

  it('keeps the server’s words for a routine this app has no text for', () => {
    const unknown = { ...inbox, key: 'brand_new' };
    expect(localizeCatalogEntry(unknown).title).toBe(inbox.title);
  });

  it('leaves English as the server sends it', () => {
    setInterfaceLanguage('en');
    expect(localizeCatalogEntry(inbox)).toBe(inbox);
  });
});

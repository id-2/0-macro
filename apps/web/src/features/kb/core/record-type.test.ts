import { describe, expect, it } from 'vitest';
import { KB_RECORD_TYPES, kbTypeFilter } from './record-type';

describe('kbTypeFilter', () => {
  it('asks for everything without a type', () => {
    expect(kbTypeFilter(undefined)).toEqual({});
  });

  it('narrows every type', () => {
    for (const type of KB_RECORD_TYPES)
      expect(kbTypeFilter(type), type).not.toEqual({});
  });

  it('lists a quote card as a quote, not as a document', () => {
    expect(kbTypeFilter('quote')).toEqual({ quotes: true });
    expect(kbTypeFilter('document')?.quotes).toBe(false);
  });

  it('stays within the file types of a Smart Group', () => {
    expect(kbTypeFilter(undefined, ['pdf'])).toEqual({ fileTypes: ['pdf'] });
    expect(kbTypeFilter('quote', ['md'])).toEqual({
      fileTypes: ['md'],
      quotes: true,
    });
    expect(kbTypeFilter('image', ['pdf', '.PNG'])).toEqual({
      fileTypes: ['png'],
    });
  });

  it('finds nothing when the Smart Group leaves the type out', () => {
    expect(kbTypeFilter('image', ['pdf'])).toBeUndefined();
  });
});

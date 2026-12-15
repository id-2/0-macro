import { describe, expect, it } from 'vitest';
import {
  buildKbUri,
  formatByteSize,
  isRejectedKbScheme,
  parseKbUri,
} from './kb-uri';

describe('kb-uri', () => {
  it('builds and parses canonical rox://kb/<id> URIs', () => {
    const uri = buildKbUri('doc_42');
    expect(uri).toBe('rox://kb/doc_42');
    expect(parseKbUri(uri)).toEqual({ kind: 'id', id: 'doc_42' });
    expect(parseKbUri('rox://kb/doc_42?view=inspector')).toEqual({
      kind: 'id',
      id: 'doc_42',
    });
  });

  it('rejects x-devonthink* and x-rox:// schemes explicitly', () => {
    expect(isRejectedKbScheme('x-devonthink-item://123')).toBe(true);
    expect(isRejectedKbScheme('X-DEVONTHINK://123')).toBe(true);
    expect(isRejectedKbScheme('x-rox://kb/123')).toBe(true);
    expect(parseKbUri('x-devonthink-item://123')).toEqual({ kind: 'invalid' });
    expect(parseKbUri('x-rox://kb/123')).toEqual({ kind: 'invalid' });
    expect(parseKbUri('obsidian://open?file=note')).toEqual({
      kind: 'invalid',
    });
  });

  it('treats plain text search terms as non-URI queries', () => {
    expect(parseKbUri('')).toEqual({ kind: 'empty' });
    expect(parseKbUri('hexagonal architecture')).toEqual({ kind: 'empty' });
  });

  it('formats byte sizes cleanly via localized Intl.NumberFormat', () => {
    expect(formatByteSize(512, 'en')).toBe(
      new Intl.NumberFormat('en', {
        style: 'unit',
        unit: 'byte',
        unitDisplay: 'short',
        maximumFractionDigits: 0,
      }).format(512)
    );
    expect(formatByteSize(2000, 'en')).toBe('2.0 kB');
    expect(formatByteSize(1_500_000, 'en')).toBe('1.5 MB');
    expect(formatByteSize(512, 'ru')).toBe(
      new Intl.NumberFormat('ru', {
        style: 'unit',
        unit: 'byte',
        unitDisplay: 'short',
        maximumFractionDigits: 0,
      }).format(512)
    );
  });
});

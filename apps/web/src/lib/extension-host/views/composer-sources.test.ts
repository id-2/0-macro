import type { ComposerSourceRow } from '@rox-one/extension-sdk';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  composerRowMarkdown,
  MAX_COMPOSER_SOURCE_ROWS,
  parseComposerRows,
} from '../primitives/composer-sources';
import { queryComposerGroup } from './composer-sources';
import { toolResultQualifier } from './extension-slot';

const request = { role: 'mention' as const, query: 'ro' };

describe('queryComposerGroup', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('shows a source that answers within 300 ms', async () => {
    const rows: ComposerSourceRow[] = [{ id: 'a', label: 'Alpha' }];
    const host = {
      queryComposerSource: vi.fn(async () => ({ ok: true as const, rows })),
    };
    await expect(
      queryComposerGroup(host, 'rox.sample/m', request)
    ).resolves.toEqual({ status: 'ready', rows });
  });

  it('gives up on a slow source at 300 ms so the other groups never wait', async () => {
    const host = {
      queryComposerSource: vi.fn(
        () => new Promise<{ ok: false }>(() => undefined)
      ),
    };
    let settled: unknown;
    void queryComposerGroup(host, 'rox.sample/m', request).then((answer) => {
      settled = answer;
    });
    await vi.advanceTimersByTimeAsync(299);
    expect(settled).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(settled).toEqual({ status: 'failed' });
  });

  it('turns a failed source into an error row', async () => {
    const host = {
      queryComposerSource: vi.fn(async () => ({ ok: false as const })),
    };
    await expect(
      queryComposerGroup(host, 'rox.sample/m', request)
    ).resolves.toEqual({ status: 'failed' });
  });
});

describe('parseComposerRows', () => {
  it('keeps at most 20 well-formed rows and drops the rest', () => {
    const many = Array.from({ length: 30 }, (_, i) => ({
      id: `r${i}`,
      label: `Row ${i}`,
    }));
    expect(parseComposerRows(many)).toHaveLength(MAX_COMPOSER_SOURCE_ROWS);
    expect(
      parseComposerRows([
        { id: 'ok', label: 'Ok' },
        { id: 'ok', label: 'Duplicate' },
        { id: 'no-label' },
        {
          id: 'js',
          label: 'Bad',
          insert: { kind: 'link', href: 'javascript:alert(1)' },
        },
        { id: 'x', label: 'Unknown', insert: { kind: 'html', html: '<b>' } },
      ])
    ).toEqual([{ id: 'ok', label: 'Ok' }]);
    expect(parseComposerRows({ rows: [] })).toBeUndefined();
  });
});

describe('composerRowMarkdown', () => {
  it('inserts a link that stays readable without the package', () => {
    expect(
      composerRowMarkdown({
        id: 'a',
        label: 'Spec [v2]',
        insert: { kind: 'link', href: 'https://example.com/a_(b)' },
      })
    ).toBe('[Spec \\[v2\\]](https://example.com/a_%28b%29)');
    expect(
      composerRowMarkdown({
        id: 't',
        label: 'Sign-off',
        insert: { kind: 'text', text: '/sign-off' },
      })
    ).toBe('/sign-off');
  });
});

describe('toolResultQualifier', () => {
  it('spells a tool name as a manifest qualifier', () => {
    expect(toolResultQualifier('read_document')).toBe('read-document');
    expect(toolResultQualifier('ReadDocument')).toBe('read-document');
    expect(toolResultQualifier('ext__rox_sample__run')).toBe(
      'ext-rox-sample-run'
    );
    expect(toolResultQualifier('_')).toBeUndefined();
  });
});

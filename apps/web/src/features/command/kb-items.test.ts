import { describe, expect, it } from 'vitest';
import {
  buildKbOpenPath,
  copyKbUriToClipboard,
  kbSummaryToCommandItem,
  resolveKbQueryIntent,
} from './kb-items';
import { rankCommandSearchItems } from './rank-command-search-items';

import type { CommandMenuItem } from './useCommandItems';

describe('command palette KB search & rox://kb links', () => {
  it('accepts canonical rox://kb/<id> URIs and rejects x-devonthink* / x-rox://', () => {
    const valid = resolveKbQueryIntent('rox://kb/doc_99');
    expect(valid).toBeDefined();
    expect(valid?.rejected).toBe(false);
    expect(valid?.recordId).toBe('doc_99');
    expect(buildKbOpenPath({ recordId: 'doc_99' })).toBe('/kb?record=doc_99');
    expect(
      buildKbOpenPath({
        recordId: 'doc_99',
        groupId: 'grp_1',
        revealGroup: true,
      })
    ).toBe('/kb?group=grp_1&record=doc_99');

    const devon = resolveKbQueryIntent('x-devonthink-item://1234');
    expect(devon?.rejected).toBe(true);

    const xRox = resolveKbQueryIntent('x-rox://kb/doc_99');
    expect(xRox?.rejected).toBe(true);
  });

  it('orders KB hits by explicit rank descending alongside command results', () => {
    const low = kbSummaryToCommandItem({
      id: 'rec_low',
      uri: 'rox://kb/rec_low',
      kbDatabaseId: 'db_1',
      groupId: 'grp_1',
      groupName: 'Architecture',
      name: 'Hexagonal Checklist',
      fileType: 'md',
      inboxState: 'filed',
      captureSource: 'upload',
      sourceUrl: null,
      byteSize: 20,
      snippet: 'Secondary match',
      rank: 0.42,
      tags: [],
      createdAt: '2026-12-12T00:00:00Z',
      updatedAt: '2026-12-12T00:00:00Z',
    });
    const high = kbSummaryToCommandItem({
      id: 'rec_high',
      uri: 'rox://kb/rec_high',
      kbDatabaseId: 'db_1',
      groupId: 'grp_1',
      groupName: 'Architecture',
      name: 'Hexagonal Adapter Design',
      fileType: 'md',
      inboxState: 'filed',
      captureSource: 'upload',
      sourceUrl: null,
      byteSize: 40,
      snippet: 'Primary match',
      rank: 0.96,
      tags: [],
      createdAt: '2026-12-12T00:00:00Z',
      updatedAt: '2026-12-12T00:00:00Z',
    });

    const cmdItem: CommandMenuItem = {
      id: 'cmd:settings',
      kind: 'command',
      bucket: 'command',
      searchText: 'Hexagonal Settings',
      sortTimestamp: 0,
      timestamps: { viewedAt: new Date(0) },
      data: {
        description: 'Hexagonal Settings',
        scopeId: 'command-menu',
        runWithInputFocused: true,
      },
    };
    const ranked = rankCommandSearchItems([cmdItem, low, high], 'hexagonal', {
      preserveAdditionalEntityMatches: true,
      teammateIds: new Set(),
      viewerId: 'user-1',
    });
    expect(ranked.map((item) => item.id)).toEqual([
      'kb:rec_high',
      'kb:rec_low',
      'cmd:settings',
    ]);
  });

  it('preserves KB results without preserveAdditionalEntityMatches and prioritizes nameMatchRank over kbScore', () => {
    const snippetOnlyHighRank = kbSummaryToCommandItem({
      id: 'rec_snippet',
      uri: 'rox://kb/rec_snippet',
      kbDatabaseId: 'db_1',
      groupId: null,
      groupName: null,
      name: 'Quarterly Operating Memo',
      fileType: 'md',
      inboxState: 'inbox',
      captureSource: 'upload',
      sourceUrl: null,
      byteSize: 100,
      snippet: 'Deep dive into indexing architecture',
      rank: 0.99,
      tags: [],
      createdAt: '2026-12-12T00:00:00Z',
      updatedAt: '2026-12-12T00:00:00Z',
    });
    const exactTitleLowerRank = kbSummaryToCommandItem({
      id: 'rec_title',
      uri: 'rox://kb/rec_title',
      kbDatabaseId: 'db_1',
      groupId: null,
      groupName: null,
      name: 'quantum',
      fileType: 'md',
      inboxState: 'inbox',
      captureSource: 'upload',
      sourceUrl: null,
      byteSize: 50,
      snippet: 'Exact title match',
      rank: 0.35,
      tags: [],
      createdAt: '2026-12-12T00:00:00Z',
      updatedAt: '2026-12-12T00:00:00Z',
    });

    const ranked = rankCommandSearchItems(
      [snippetOnlyHighRank, exactTitleLowerRank],
      'quantum',
      {
        preserveAdditionalEntityMatches: false,
        teammateIds: new Set(),
        viewerId: 'user-1',
      }
    );
    expect(ranked.map((item) => item.id)).toEqual([
      'kb:rec_title',
      'kb:rec_snippet',
    ]);
  });

  it('separates unsupported URI validation from clipboard write failures', async () => {
    const failures: string[] = [];
    let writeCalled = false;

    await copyKbUriToClipboard('x-devonthink-item://1234', {
      writeText: async () => {
        writeCalled = true;
      },
      onFailure: (msg) => failures.push(msg),
    });
    expect(writeCalled).toBe(false);
    expect(failures).toHaveLength(1);
    const unsupportedMsg = failures[0];

    await copyKbUriToClipboard('rox://kb/doc_99', {
      writeText: async () => {
        writeCalled = true;
        throw new Error('Clipboard permission denied');
      },
      onFailure: (msg) => failures.push(msg),
    });
    expect(writeCalled).toBe(true);
    expect(failures).toHaveLength(2);
    expect(failures[1]).not.toBe(unsupportedMsg);
  });
});

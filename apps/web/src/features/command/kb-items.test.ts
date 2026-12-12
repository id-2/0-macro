import { describe, expect, it } from 'vitest';
import {
  buildKbOpenPath,
  kbSummaryToCommandItem,
  resolveKbQueryIntent,
} from './kb-items';
import { rankCommandSearchItems } from './rank-command-search-items';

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

    const ranked = rankCommandSearchItems([low, high], 'hexagonal', {
      preserveAdditionalEntityMatches: true,
    });
    expect(ranked.map((item) => item.id)).toEqual([
      'kb:rec_high',
      'kb:rec_low',
    ]);
  });
});

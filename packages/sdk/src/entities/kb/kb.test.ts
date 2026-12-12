import { describe, expect, test } from 'bun:test';
import { Rox } from '../../macro';
import { RoxClient } from '../../utils/client';
import { KbDatabase } from './database';
import { KbGroup } from './group';
import { KbRecord } from './record';
import { KbSmartGroup } from './smart-group';

function makeStubClient() {
  const client = new RoxClient({
    token: 'test-key',
    webAppUrl: 'https://rox.one',
  });
  return client;
}

describe('KB SDK namespace and handles', () => {
  test('canonical rox://kb/<id> URIs are accepted and legacy schemes rejected', () => {
    const client = makeStubClient();
    const record = KbRecord.byId(client, 'rox://kb/doc_123');
    expect(record.id).toBe('doc_123');
    expect(record.uri()).toBe('rox://kb/doc_123');
    expect(record.webUrl()).toBe('https://rox.one/kb?record=doc_123');
    expect(record.toJSON()).toEqual({
      id: 'doc_123',
      uri: 'rox://kb/doc_123',
      url: 'https://rox.one/kb?record=doc_123',
    });

    expect(() => KbRecord.byId(client, 'x-rox://kb/doc_123')).toThrow();
    expect(() =>
      KbRecord.byId(client, 'x-devonthink-item://ABC-123'),
    ).toThrow();
  });

  test('wraps bootstrap, database, group, record, search, tags, and smart group operations with handle arguments', async () => {
    const calls: string[] = [];
    const rox = new Rox({ token: 'test-key', webAppUrl: 'https://rox.one' });
    const now = '2026-12-12T00:00:00Z';
    const dbDto = {
      id: 'db-1',
      userId: 'user-1',
      teamId: null,
      rootProjectId: 'proj-root-1',
      name: 'Inbox',
      description: 'Universal Inbox',
      isDefaultInbox: true,
      createdAt: now,
      updatedAt: now,
    };
    const groupDto = {
      projectId: 'grp-1',
      kbDatabaseId: 'db-1',
      parentProjectId: 'proj-root-1',
      name: 'Research',
      isInboxGroup: false,
      icon: null,
      recordCount: 1,
      createdAt: now,
      updatedAt: now,
    };
    const summaryDto = {
      id: 'rec-1',
      uri: 'rox://kb/rec-1',
      kbDatabaseId: 'db-1',
      groupId: 'grp-1',
      groupName: 'Research',
      name: 'Architecture Note.md',
      fileType: 'md',
      inboxState: 'filed' as const,
      captureSource: 'upload' as const,
      sourceUrl: null,
      byteSize: 42,
      snippet: 'Hexagonal architecture note',
      rank: 0.92,
      tags: [{ optionId: 'tag-1', name: 'architecture', color: null }],
      createdAt: now,
      updatedAt: now,
    };
    const detailDto = {
      ...summaryDto,
      sourceMeta: {},
      emlHeaders: null,
      contentSha256: 'abc',
      extractedText: 'Hexagonal architecture note',
      inboundLinks: [],
      outboundLinks: [],
      seeAlso: [
        {
          id: 'rec-2',
          uri: 'rox://kb/rec-2',
          name: 'Related Spec',
          fileType: 'md',
          groupId: 'grp-1',
          groupName: 'Research',
          rank: 0.77,
          tags: [],
        },
      ],
    };
    const smartGroupDto = {
      id: 'sg-1',
      name: 'Architecture Docs',
      userId: 'user-1',
      sharedTeamId: null,
      revision: 1,
      config: {
        kind: 'kb_smart_group',
        version: 1,
        predicate: { query: 'hexagonal', tagNames: ['architecture'] },
        sort: 'rank' as const,
        sortDirection: 'desc' as const,
        limit: 25,
      },
      matchCount: 1,
      createdAt: now,
      updatedAt: now,
    };

    Object.assign(rox._client.storage, {
      kbBootstrap: async () => {
        calls.push('kbBootstrap');
        return {
          data: {
            defaultDatabaseId: 'db-1',
            inboxCount: 0,
            databases: [dbDto],
            groups: [groupDto],
            smartGroups: [smartGroupDto],
          },
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateDatabase: async () => {
        calls.push('kbCreateDatabase');
        return { data: dbDto, response: new Response(null, { status: 200 }) };
      },
      kbCreateGroup: async () => {
        calls.push('kbCreateGroup');
        return {
          data: groupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateRecord: async () => {
        calls.push('kbCreateRecord');
        return {
          data: summaryDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbGetRecord: async () => {
        calls.push('kbGetRecord');
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateRecord: async () => {
        calls.push('kbUpdateRecord');
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateRecordTags: async () => {
        calls.push('kbUpdateRecordTags');
        return {
          data: { tags: summaryDto.tags },
          response: new Response(null, { status: 200 }),
        };
      },
      kbSearch: async () => {
        calls.push('kbSearch');
        return {
          data: { items: [summaryDto], totalCount: 1, nextCursor: null },
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateSmartGroup: async () => {
        calls.push('kbCreateSmartGroup');
        return {
          data: smartGroupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateSmartGroup: async () => {
        calls.push('kbUpdateSmartGroup');
        return {
          data: smartGroupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbRunSmartGroup: async () => {
        calls.push('kbRunSmartGroup');
        return {
          data: {
            smartGroup: smartGroupDto,
            items: [summaryDto],
            totalCount: 1,
            nextCursor: null,
          },
          response: new Response(null, { status: 200 }),
        };
      },
      kbDeleteSmartGroup: async () => {
        calls.push('kbDeleteSmartGroup');
        return {
          data: undefined,
          response: new Response(null, { status: 204 }),
        };
      },
    });

    const boot = await rox.kb.bootstrap();
    expect(boot.defaultDatabase).toBeInstanceOf(KbDatabase);
    expect(boot.groups[0]).toBeInstanceOf(KbGroup);
    expect(boot.smartGroups[0]).toBeInstanceOf(KbSmartGroup);

    const db = await rox.kb.createDatabase({ name: 'Inbox' });
    const grp = await rox.kb.createGroup(db, { name: 'Research' });
    const rec = await rox.kb.createRecord({
      database: db,
      group: grp,
      title: 'Architecture Note.md',
      content: 'Hexagonal architecture note',
      tags: ['architecture'],
    });
    expect(rec).toBeInstanceOf(KbRecord);
    expect(await rec.name()).toBe('Architecture Note.md');
    expect((await rec.seeAlso())[0]?.record).toBeInstanceOf(KbRecord);

    await rec.update({ group: grp, inboxState: 'filed' });
    await rec.updateTags({ add: ['architecture'] });

    const page = await rox.kb.search({ query: 'hexagonal', database: db });
    expect(page.totalCount).toBe(1);
    expect(page.items[0]?.record).toBeInstanceOf(KbRecord);

    const sg = await rox.kb.createSmartGroup({
      name: 'Architecture Docs',
      predicate: { query: 'hexagonal', tagNames: ['architecture'] },
    });
    await sg.update({ name: 'Architecture Docs v2' });
    const runRes = await rox.kb.runSmartGroup(sg);
    expect(runRes.totalCount).toBe(1);
    await sg.delete();

    expect(calls).toEqual([
      'kbBootstrap',
      'kbCreateDatabase',
      'kbCreateGroup',
      'kbCreateRecord',
      'kbGetRecord',
      'kbUpdateRecord',
      'kbUpdateRecordTags',
      'kbSearch',
      'kbCreateSmartGroup',
      'kbUpdateSmartGroup',
      'kbRunSmartGroup',
      'kbDeleteSmartGroup',
    ]);
  });
});

import { describe, expect, test } from 'bun:test';
import { Rox } from '../../macro';
import { RoxNotFoundError } from '../../utils';
import { RoxClient } from '../../utils/client';
import { KbDatabase } from './database';
import { KbGroup } from './group';
import { KbRecord } from './record';
import { KbSmartGroup } from './smart-group';
import { KbSmartRule } from './smart-rule';

function makeStubClient() {
  const client = new RoxClient({
    token: 'test-key',
    webAppUrl: 'https://rox.one',
  });
  return client;
}

describe('KB SDK namespace and handles', () => {
  test('canonical rox://kb/<id> URIs are accepted case-insensitively and legacy schemes rejected', () => {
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

    const upper = KbRecord.byId(client, 'ROX://KB/doc_Upper?view=1');
    expect(upper.id).toBe('doc_Upper');

    expect(() => KbRecord.byId(client, 'x-rox://kb/doc_123')).toThrow();
    expect(() =>
      KbRecord.byId(client, 'x-devonthink-item://ABC-123'),
    ).toThrow();
  });

  test('wraps bootstrap, database, group, record, search, tags, and smart group operations with exact request args', async () => {
    const calls: Array<{ op: string; args?: unknown }> = [];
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
        calls.push({ op: 'kbBootstrap' });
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
      kbCreateDatabase: async (args: unknown) => {
        calls.push({ op: 'kbCreateDatabase', args });
        return { data: dbDto, response: new Response(null, { status: 200 }) };
      },
      kbCreateGroup: async (args: unknown) => {
        calls.push({ op: 'kbCreateGroup', args });
        return {
          data: groupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateRecord: async (args: unknown) => {
        calls.push({ op: 'kbCreateRecord', args });
        return {
          data: summaryDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbGetRecord: async (args: unknown) => {
        calls.push({ op: 'kbGetRecord', args });
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateRecord: async (args: unknown) => {
        calls.push({ op: 'kbUpdateRecord', args });
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateRecordTags: async (args: unknown) => {
        calls.push({ op: 'kbUpdateRecordTags', args });
        return {
          data: { tags: summaryDto.tags },
          response: new Response(null, { status: 200 }),
        };
      },
      kbSearch: async (args: unknown) => {
        calls.push({ op: 'kbSearch', args });
        return {
          data: { items: [summaryDto], totalCount: 1, nextCursor: null },
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateSmartGroup: async (args: unknown) => {
        calls.push({ op: 'kbCreateSmartGroup', args });
        return {
          data: smartGroupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateSmartGroup: async (args: unknown) => {
        calls.push({ op: 'kbUpdateSmartGroup', args });
        return {
          data: smartGroupDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbRunSmartGroup: async (args: unknown) => {
        calls.push({ op: 'kbRunSmartGroup', args });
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
      kbDeleteSmartGroup: async (args: unknown) => {
        calls.push({ op: 'kbDeleteSmartGroup', args });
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

    await expect(rox.kb.database('missing-db').name()).rejects.toBeInstanceOf(
      RoxNotFoundError,
    );

    const db = await rox.kb.createDatabase({ name: 'Inbox' });
    await expect(
      db.createGroup({ name: 'Invalid', bogus: true } as unknown as {
        name: string;
      }),
    ).rejects.toThrow();

    const grp = await rox.kb.createGroup(db, { name: 'Research' });
    const rec = await rox.kb.createRecord({
      database: db,
      group: grp,
      documentId: 'doc-existing-1',
      title: 'Architecture Note.md',
      content: 'Hexagonal architecture note',
      tags: ['architecture'],
    });
    expect(rec).toBeInstanceOf(KbRecord);
    expect(await rec.name()).toBe('Architecture Note.md');
    expect((await rec.seeAlso())[0]?.record).toBeInstanceOf(KbRecord);

    await rec.update({ group: grp, inboxState: 'filed' });
    await rec.updateTags({ add: ['architecture'] });

    const page = await rox.kb.search({
      query: 'hexagonal',
      database: db,
      sortDirection: 'asc',
    });
    expect(page.totalCount).toBe(1);
    expect(page.items[0]?.record).toBeInstanceOf(KbRecord);

    const sg = await rox.kb.createSmartGroup({
      name: 'Architecture Docs',
      predicate: { query: 'hexagonal', tagNames: ['architecture'] },
      sortDirection: 'desc',
    });
    await sg.update({ name: 'Architecture Docs v2', revision: 1 });
    const runRes = await rox.kb.runSmartGroup(sg);
    expect(runRes.totalCount).toBe(1);
    await sg.delete();

    expect(calls.map((c) => c.op)).toEqual([
      'kbBootstrap',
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

    expect(calls[2]?.args).toEqual({
      body: { name: 'Inbox', description: undefined, teamId: null },
    });
    expect(calls[3]?.args).toEqual({
      body: {
        databaseId: 'db-1',
        name: 'Research',
        parentGroupId: null,
        icon: null,
      },
    });
    expect(calls[4]?.args).toMatchObject({
      body: {
        documentId: 'doc-existing-1',
        databaseId: 'db-1',
        groupId: 'grp-1',
        title: 'Architecture Note.md',
        tags: ['architecture'],
      },
    });
    expect(calls[6]?.args).toEqual({
      path: { id: 'rec-1' },
      body: {
        name: null,
        groupId: 'grp-1',
        clearGroup: false,
        inboxState: 'filed',
        content: null,
      },
    });
    expect(calls[8]?.args).toMatchObject({
      body: {
        query: 'hexagonal',
        databaseId: 'db-1',
        sortDirection: 'asc',
      },
    });
    expect(calls[10]?.args).toMatchObject({
      path: { id: 'sg-1' },
      body: {
        name: 'Architecture Docs v2',
        revision: 1,
      },
    });
    expect(calls[12]?.args).toEqual({
      path: { id: 'sg-1' },
    });
  });

  test('throws RoxNotFoundError when group or smartGroup id is absent from bootstrap', async () => {
    const rox = new Rox({ token: 'test-key', webAppUrl: 'https://rox.one' });
    Object.assign(rox._client.storage, {
      kbBootstrap: async () => ({
        data: {
          defaultDatabaseId: 'db-1',
          inboxCount: 0,
          databases: [],
          groups: [],
          smartGroups: [],
        },
        response: new Response(null, { status: 200 }),
      }),
    });

    await expect(rox.kb.group('missing-group').name()).rejects.toBeInstanceOf(
      RoxNotFoundError,
    );
    await expect(rox.kb.smartGroup('missing-sg').name()).rejects.toBeInstanceOf(
      RoxNotFoundError,
    );
  });

  test('wraps database-wide tags, replicants, classify, and smart rules with handle conversion', async () => {
    const calls: Array<{ op: string; args?: unknown }> = [];
    const rox = new Rox({ token: 'test-key', webAppUrl: 'https://rox.one' });
    const now = '2026-12-21T00:00:00Z';
    const db = rox.kb.database('db-1');
    const grpPrimary = rox.kb.group('grp-1');
    const grpReplica = rox.kb.group('grp-2');

    const baseDetail = {
      id: 'rec-1',
      uri: 'rox://kb/rec-1',
      kbDatabaseId: 'db-1',
      groupId: 'grp-1',
      groupName: 'Research',
      replicantGroupIds: ['grp-2'],
      isReplicant: true,
      name: 'Spec.pdf',
      fileType: 'pdf',
      mimeType: 'application/pdf',
      uploaded: true,
      contentLocation: 'kb/blobs/sha256hex',
      inboxState: 'filed' as const,
      captureSource: 'upload' as const,
      sourceUrl: null,
      sourceMeta: {},
      emlHeaders: null,
      byteSize: 1024,
      contentSha256: 'sha256hex',
      extractedText: 'Vector search architecture',
      tags: [],
      inboundLinks: [],
      outboundLinks: [],
      seeAlso: [],
      createdAt: now,
      updatedAt: now,
    };

    const ruleDto = {
      id: 'rule-1',
      databaseId: 'db-1',
      name: 'Auto-replicate PDFs',
      enabled: true,
      triggerKind: 'on_import' as const,
      filterQuery: 'type:pdf',
      actions: [
        { kind: 'add_tags' as const, tags: ['pdf'] },
        { kind: 'replicate_to_group' as const, groupId: 'grp-2' },
      ],
      createdBy: 'user-1',
      createdAt: now,
      updatedAt: now,
    };

    Object.assign(rox._client.storage, {
      kbListTags: async (args: unknown) => {
        calls.push({ op: 'kbListTags', args });
        return {
          data: {
            tags: [
              {
                optionId: 'opt-1',
                name: 'architecture',
                color: '#6366F1',
                recordCount: 9,
              },
            ],
          },
          response: new Response(null, { status: 200 }),
        };
      },
      kbAddReplicant: async (args: unknown) => {
        calls.push({ op: 'kbAddReplicant', args });
        return {
          data: baseDetail,
          response: new Response(null, { status: 200 }),
        };
      },
      kbRemoveReplicant: async (args: unknown) => {
        calls.push({ op: 'kbRemoveReplicant', args });
        return {
          data: { ...baseDetail, replicantGroupIds: [], isReplicant: false },
          response: new Response(null, { status: 200 }),
        };
      },
      kbClassifyRecord: async (args: unknown) => {
        calls.push({ op: 'kbClassifyRecord', args });
        return {
          data: {
            recordId: 'rec-1',
            suggestedGroups: [
              {
                groupId: 'grp-2',
                groupName: 'Secondary Vault',
                score: 0.93,
                reasons: ['vector_similarity', 'lexical_overlap'],
              },
            ],
            suggestedTags: [
              {
                optionId: 'opt-1',
                name: 'architecture',
                color: null,
                score: 0.88,
              },
            ],
          },
          response: new Response(null, { status: 200 }),
        };
      },
      kbListSmartRules: async (args: unknown) => {
        calls.push({ op: 'kbListSmartRules', args });
        return {
          data: { rules: [ruleDto] },
          response: new Response(null, { status: 200 }),
        };
      },
      kbCreateSmartRule: async (args: unknown) => {
        calls.push({ op: 'kbCreateSmartRule', args });
        return {
          data: ruleDto,
          response: new Response(null, { status: 200 }),
        };
      },
      kbUpdateSmartRule: async (args: unknown) => {
        calls.push({ op: 'kbUpdateSmartRule', args });
        return {
          data: { ...ruleDto, enabled: false },
          response: new Response(null, { status: 200 }),
        };
      },
      kbRunSmartRule: async (args: unknown) => {
        calls.push({ op: 'kbRunSmartRule', args });
        return {
          data: {
            rule: ruleDto,
            matchedCount: 2,
            modifiedRecordIds: ['rec-1', 'rec-2'],
            startedRoutineIds: ['routine-1'],
            failedRoutineIds: [],
          },
          response: new Response(null, { status: 200 }),
        };
      },
      kbDeleteSmartRule: async (args: unknown) => {
        calls.push({ op: 'kbDeleteSmartRule', args });
        return {
          data: undefined,
          response: new Response(null, { status: 200 }),
        };
      },
    });

    const dbTags = await db.tags();
    expect(dbTags[0]?.recordCount).toBe(9);
    const allTags = await rox.kb.tags();
    expect(allTags).toHaveLength(1);

    const rec = rox.kb.record('rec-1');
    await rec.addReplicant(grpReplica);
    expect(await rec.isReplicant()).toBe(true);
    expect(await rec.uploaded()).toBe(true);
    const repGroups = await rec.replicantGroups();
    expect(repGroups[0]).toBeInstanceOf(KbGroup);
    expect(repGroups[0]?.id).toBe('grp-2');

    const classified = await rec.classify();
    expect(classified.suggestedGroups[0]?.group).toBeInstanceOf(KbGroup);
    expect(classified.suggestedGroups[0]?.group.id).toBe('grp-2');
    expect(classified.suggestedTags[0]?.name).toBe('architecture');

    await rec.removeReplicant(grpReplica);
    expect(await rec.isReplicant()).toBe(false);

    const rule = await rox.kb.createSmartRule(db, {
      name: 'Auto-replicate PDFs',
      triggerKind: 'on_import',
      filterQuery: 'type:pdf',
      actions: [
        { kind: 'add_tags', tags: ['pdf'] },
        { kind: 'replicate_to_group', group: grpReplica },
        { kind: 'move_to_group', group: grpPrimary },
        { kind: 'run_routine', routine: rox.routines.byId('routine-1') },
      ],
    });
    expect(rule).toBeInstanceOf(KbSmartRule);
    expect(calls.find((c) => c.op === 'kbCreateSmartRule')?.args).toMatchObject(
      {
        body: {
          actions: [
            { kind: 'add_tags', tags: ['pdf'] },
            { kind: 'replicate_to_group', groupId: 'grp-2' },
            { kind: 'move_to_group', groupId: 'grp-1' },
            { kind: 'run_routine', routineId: 'routine-1' },
          ],
        },
      },
    );

    const listedRules = await db.smartRules();
    expect(listedRules[0]).toBeInstanceOf(KbSmartRule);

    await rule.update({ enabled: false });
    expect(await rule.enabled()).toBe(false);

    const exec = await rule.run();
    expect(exec.matchedCount).toBe(2);
    expect(exec.modifiedRecords[0]).toBeInstanceOf(KbRecord);
    expect(exec.startedRoutines.map((r) => r.id)).toEqual(['routine-1']);
    expect(exec.failedRoutines).toEqual([]);

    await rule.delete();

    expect(calls.map((c) => c.op)).toEqual([
      'kbListTags',
      'kbListTags',
      'kbAddReplicant',
      'kbClassifyRecord',
      'kbRemoveReplicant',
      'kbCreateSmartRule',
      'kbListSmartRules',
      'kbUpdateSmartRule',
      'kbRunSmartRule',
      'kbDeleteSmartRule',
    ]);
  });
});

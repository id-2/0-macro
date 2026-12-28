import { KB_URI_PREFIX } from '@app/features/kb/core/kb-uri';
import { statusError } from '@core/util/safeFetch';
import type { CaptureSource } from '@service-storage/generated/schemas/captureSource';
import type { CreateKbDatabaseCommand } from '@service-storage/generated/schemas/createKbDatabaseCommand';
import type { CreateKbGroupCommand } from '@service-storage/generated/schemas/createKbGroupCommand';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import type { EmlParsedHeaders } from '@service-storage/generated/schemas/emlParsedHeaders';
import type { InboxState } from '@service-storage/generated/schemas/inboxState';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import type { KbDatabase } from '@service-storage/generated/schemas/kbDatabase';
import type { KbGroup } from '@service-storage/generated/schemas/kbGroup';
import type { KbLink } from '@service-storage/generated/schemas/kbLink';
import type { KbRecordDetail } from '@service-storage/generated/schemas/kbRecordDetail';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import type { KbSearchResult } from '@service-storage/generated/schemas/kbSearchResult';
import type { KbSeeAlsoItem } from '@service-storage/generated/schemas/kbSeeAlsoItem';
import type { KbSmartGroup } from '@service-storage/generated/schemas/kbSmartGroup';
import type { KbSmartGroupRunResult } from '@service-storage/generated/schemas/kbSmartGroupRunResult';
import type { KbTag } from '@service-storage/generated/schemas/kbTag';
import type { KbTagCount } from '@service-storage/generated/schemas/kbTagCount';
import type { KbTagsResponse } from '@service-storage/generated/schemas/kbTagsResponse';
import type { RunSmartGroupRequest } from '@service-storage/generated/schemas/runSmartGroupRequest';
import type { UpdateKbRecordCommand } from '@service-storage/generated/schemas/updateKbRecordCommand';
import type { UpdateKbRecordTagsCommand } from '@service-storage/generated/schemas/updateKbRecordTagsCommand';
import type {
  CreateKbSmartGroupPayload,
  KbSearchPayload,
  KbSortDirection,
  UpdateKbSmartGroupPayload,
} from '@service-storage/kb';
import { err, ok } from 'neverthrow';

export const FIXTURE_USER_ID = '019a0000-0000-7000-8000-000000000001';
const DEFAULT_DB_ID = '019a0000-0000-7000-8000-000000000010';
const DEFAULT_DB_ROOT = '019a0000-0000-7000-8000-000000000011';
const INITIAL_GROUP_ID = '019a0000-0000-7000-8000-000000000012';
const SEED_NOTE_ID = '019a0000-0000-7000-8000-000000000021';

interface StoredRecord {
  id: string;
  kbDatabaseId: string;
  groupId: string | null;
  inboxState: InboxState;
  captureSource: CaptureSource;
  fileType: string;
  name: string;
  extractedText: string;
  byteSize: number;
  contentSha256: string;
  sourceUrl: string | null;
  emlHeaders: EmlParsedHeaders | null;
  tags: string[];
  /** The block a quote card was saved from. */
  sourceObjectId?: string;
  createdAt: string;
  updatedAt: string;
}

export const QUOTE_CARD_ID = '019a0000-0000-7000-8000-000000000031';

let idCounter = 100;
function nextUuid(): string {
  idCounter += 1;
  return `019a0000-0000-7000-8000-${String(idCounter).padStart(12, '0')}`;
}

function nowIso(): string {
  return new Date().toISOString();
}

function decodeBase64Text(encoded: string): string {
  try {
    const binary = atob(encoded);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      bytes[i] = binary.charCodeAt(i);
    }
    const decoded = new TextDecoder('utf-8', { fatal: false }).decode(bytes);
    return decoded
      .replace(/[^\x20-\x7E\n\r\t]/g, ' ')
      .replace(/\s+/g, ' ')
      .trim();
  } catch {
    return '';
  }
}

function parseEml(rawEml: string): EmlParsedHeaders {
  const normalized = rawEml.replace(/\r\n/g, '\n');
  const splitIdx = normalized.indexOf('\n\n');
  const headerPart =
    splitIdx === -1 ? normalized : normalized.slice(0, splitIdx);
  const bodyPart = splitIdx === -1 ? '' : normalized.slice(splitIdx + 2).trim();
  const headers = new Map<string, string>();
  for (const line of headerPart.split('\n')) {
    const colon = line.indexOf(':');
    if (colon > 0) {
      headers.set(
        line.slice(0, colon).trim().toLowerCase(),
        line.slice(colon + 1).trim()
      );
    }
  }
  return {
    subject: headers.get('subject') ?? null,
    from: headers.get('from') ?? null,
    to: headers.get('to') ?? null,
    date: headers.get('date') ?? null,
    messageId: headers.get('message-id') ?? null,
    bodyText: bodyPart || normalized,
    bodyHtml: null,
  };
}

function extractUriRefs(text: string): string[] {
  const matches: string[] = [];
  const pattern = /rox:\/\/kb\/([a-zA-Z0-9_-]+)/g;
  let nextMatch = pattern.exec(text);
  while (nextMatch !== null) {
    if (nextMatch[1] && !matches.includes(nextMatch[1])) {
      matches.push(nextMatch[1]);
    }
    nextMatch = pattern.exec(text);
  }
  return matches;
}

function tokenize(text: string): Set<string> {
  return new Set(
    text
      .toLowerCase()
      .split(/[^a-z0-9_-]+/)
      .filter((tok) => tok.length >= 3)
  );
}

function extractCreatedRecordContent(
  body: CreateKbRecordCommand,
  fileType: string
): { emlHeaders: EmlParsedHeaders | null; extractedText: string } {
  if (body.rawEml || fileType === 'eml') {
    const raw =
      body.rawEml ??
      body.content ??
      (body.contentBase64 ? decodeBase64Text(body.contentBase64) : '');
    const emlHeaders = parseEml(raw);
    const extractedText = [
      emlHeaders.subject,
      emlHeaders.from,
      emlHeaders.bodyText,
    ]
      .filter(Boolean)
      .join('\n');
    return { emlHeaders, extractedText };
  }
  if (body.html) {
    return {
      emlHeaders: null,
      extractedText: body.html
        .replace(/<[^>]+>/g, ' ')
        .replace(/\s+/g, ' ')
        .trim(),
    };
  }
  if (body.content) {
    return { emlHeaders: null, extractedText: body.content };
  }
  if (body.contentBase64) {
    return {
      emlHeaders: null,
      extractedText:
        decodeBase64Text(body.contentBase64) ||
        `${body.title ?? body.fileName ?? 'document'} binary content`,
    };
  }
  return { emlHeaders: null, extractedText: '' };
}

export function createFakeKbApi(options: { quoteCard?: boolean } = {}) {
  const tagMap = new Map<string, KbTag>();
  const ensureTag = (rawName: string): KbTag => {
    const name = rawName.trim().toLowerCase();
    const existing = tagMap.get(name);
    if (existing) return existing;
    const tag: KbTag = {
      optionId: nextUuid(),
      name,
      color: null,
    };
    tagMap.set(name, tag);
    return tag;
  };
  ensureTag('research');
  ensureTag('architecture');

  const databases: KbDatabase[] = [
    {
      id: DEFAULT_DB_ID,
      name: 'Inbox',
      description: 'Universal Inbox',
      isDefaultInbox: true,
      rootProjectId: DEFAULT_DB_ROOT,
      userId: FIXTURE_USER_ID,
      teamId: null,
      createdAt: '2026-12-01T09:00:00Z',
      updatedAt: '2026-12-01T09:00:00Z',
    },
  ];

  const groups: Array<{
    projectId: string;
    kbDatabaseId: string;
    name: string;
    parentProjectId: string | null;
    icon: string | null;
    isInboxGroup: boolean;
    createdAt: string;
    updatedAt: string;
  }> = [
    {
      projectId: INITIAL_GROUP_ID,
      kbDatabaseId: DEFAULT_DB_ID,
      name: 'Research Projects',
      parentProjectId: DEFAULT_DB_ROOT,
      icon: null,
      isInboxGroup: false,
      createdAt: '2026-12-01T09:05:00Z',
      updatedAt: '2026-12-01T09:05:00Z',
    },
  ];

  const records: StoredRecord[] = [
    {
      id: SEED_NOTE_ID,
      kbDatabaseId: DEFAULT_DB_ID,
      groupId: INITIAL_GROUP_ID,
      inboxState: 'filed',
      captureSource: 'quick_capture',
      fileType: 'md',
      name: 'local-indexing-baseline.md',
      extractedText:
        'Baseline research notes covering local semantic retrieval, tsvector FTS ranking, and cross-document references.',
      byteSize: 120,
      contentSha256: 'seed0001baseline',
      sourceUrl: null,
      emlHeaders: null,
      tags: ['research', 'architecture'],
      createdAt: '2026-12-10T10:00:00Z',
      updatedAt: '2026-12-10T10:00:00Z',
    },
  ];

  if (options.quoteCard)
    records.push({
      id: QUOTE_CARD_ID,
      kbDatabaseId: DEFAULT_DB_ID,
      groupId: null,
      inboxState: 'inbox',
      captureSource: 'share',
      fileType: 'md',
      name: 'Quote about ranking',
      extractedText: 'Ranking combines text and meaning.',
      byteSize: 34,
      contentSha256: 'seed0002quote',
      sourceUrl: null,
      emlHeaders: null,
      tags: ['research'],
      sourceObjectId: '019a0000-0000-7000-8000-000000000032',
      createdAt: '2026-12-11T10:00:00Z',
      updatedAt: '2026-12-11T10:00:00Z',
    });

  const smartGroups: Array<{
    id: string;
    name: string;
    config: KbSmartGroup['config'];
    revision: number;
    createdAt: string;
    updatedAt: string;
  }> = [];

  const groupNameById = (groupId: string | null): string | null => {
    if (!groupId) return null;
    return groups.find((g) => g.projectId === groupId)?.name ?? null;
  };

  const computeRank = (rec: StoredRecord, rawQuery: string): number => {
    const cleaned = rawQuery
      .replace(/^(kb:|tag:)/i, '')
      .trim()
      .toLowerCase();
    if (!cleaned) return 0.72;
    const terms = cleaned
      .split(/\s+/)
      .map((part) => part.replace(/^tag:/i, '').trim())
      .filter(Boolean);
    if (terms.length === 0) return 0.72;
    let score = 0;
    const hayTitle = rec.name.toLowerCase();
    const hayBody = rec.extractedText.toLowerCase();
    const hayTags = rec.tags.map((tag) => tag.toLowerCase());
    for (const term of terms) {
      if (hayTitle.includes(term)) score += 0.52;
      if (hayBody.includes(term)) score += 0.34;
      if (hayTags.includes(term)) score += 0.3;
    }
    return Math.min(0.99, Math.max(0, Number(score.toFixed(2))));
  };

  const matchesSearch = (
    rec: StoredRecord,
    query: KbSearchPayload
  ): boolean => {
    if (query.inboxState && rec.inboxState !== query.inboxState) return false;
    if (query.databaseId && rec.kbDatabaseId !== query.databaseId) return false;
    if (query.groupId && rec.groupId !== query.groupId) return false;
    if (query.fileTypes && query.fileTypes.length > 0) {
      const normalized = query.fileTypes.map((ft) => ft.toLowerCase());
      if (!normalized.includes(rec.fileType.toLowerCase())) return false;
    }
    if (
      typeof query.quotes === 'boolean' &&
      query.quotes !== Boolean(rec.sourceObjectId)
    )
      return false;
    if (query.tagNames && query.tagNames.length > 0) {
      const required = query.tagNames.map((tag: string) => tag.toLowerCase());
      if (!required.every((tag: string) => rec.tags.includes(tag))) {
        return false;
      }
    }
    const raw = (query.query ?? '').trim();
    if (!raw) return true;
    const tagMatches = [...raw.matchAll(/tag:([a-zA-Z0-9_-]+)/gi)].map((m) =>
      m[1].toLowerCase()
    );
    for (const tag of tagMatches) {
      if (!rec.tags.includes(tag)) return false;
    }
    const textQuery = raw
      .replace(/tag:[a-zA-Z0-9_-]+/gi, '')
      .replace(/^kb:/i, '')
      .trim()
      .toLowerCase();
    if (!textQuery) return true;
    const terms = textQuery.split(/\s+/).filter(Boolean);
    const haystack =
      `${rec.name} ${rec.extractedText} ${rec.tags.join(' ')}`.toLowerCase();
    return terms.every((term) => haystack.includes(term));
  };

  const toSummary = (rec: StoredRecord, rawQuery: string): KbRecordSummary => ({
    id: rec.id,
    kbDatabaseId: rec.kbDatabaseId,
    groupId: rec.groupId,
    groupName: groupNameById(rec.groupId),
    name: rec.name,
    fileType: rec.fileType,
    inboxState: rec.inboxState,
    captureSource: rec.captureSource,
    byteSize: rec.byteSize,
    sourceUrl: rec.sourceUrl,
    snippet: rec.extractedText.slice(0, 140),
    tags: rec.tags.map(ensureTag),
    rank: computeRank(rec, rawQuery),
    uri: `${KB_URI_PREFIX}${rec.id}`,
    createdAt: rec.createdAt,
    updatedAt: rec.updatedAt,
  });

  const parseOffsetCursor = (
    cursor: string | null | undefined
  ): number | null => {
    if (cursor === undefined || cursor === null) return 0;
    const trimmed = cursor.trim();
    if (!trimmed) return 0;
    if (!/^\d+$/.test(trimmed)) return null;
    const parsed = Number.parseInt(trimmed, 10);
    return Number.isSafeInteger(parsed) && parsed >= 0 ? parsed : null;
  };

  const runSearch = (
    query: KbSearchPayload,
    offset: number
  ): KbSearchResult => {
    const rawQuery = query.query ?? '';
    const filtered = records.filter((rec) => matchesSearch(rec, query));
    const sortDir = query.sortDirection === 'asc' ? 1 : -1;
    const sorted = [...filtered].sort((a, b) => {
      if (query.sort === 'rank') {
        const diff = computeRank(a, rawQuery) - computeRank(b, rawQuery);
        if (diff !== 0) return diff * sortDir;
      }
      if (query.sort === 'name') {
        return a.name.localeCompare(b.name) * sortDir;
      }
      if (query.sort === 'created_at') {
        return (
          (new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime()) *
          sortDir
        );
      }
      return (
        (new Date(a.updatedAt).getTime() - new Date(b.updatedAt).getTime()) *
        sortDir
      );
    });
    const limit = query.limit ?? 25;
    const page = sorted
      .slice(offset, offset + limit)
      .map((rec) => toSummary(rec, rawQuery));
    return {
      items: page,
      totalCount: filtered.length,
      nextCursor:
        offset + limit < filtered.length ? String(offset + limit) : null,
    };
  };

  const computeSmartGroupCount = (config: KbSmartGroup['config']): number => {
    const predicate = config.predicate;
    return records.filter((rec) =>
      matchesSearch(rec, {
        query: predicate?.query ?? null,
        databaseId: predicate?.databaseId ?? null,
        groupId: predicate?.groupId ?? null,
        inboxState: predicate?.inboxState ?? null,
        tagNames: predicate?.tagNames ?? [],
        fileTypes: predicate?.fileTypes ?? [],
      })
    ).length;
  };

  const buildSmartGroupDto = (
    sg: (typeof smartGroups)[number]
  ): KbSmartGroup => ({
    id: sg.id,
    name: sg.name,
    userId: FIXTURE_USER_ID,
    sharedTeamId: null,
    revision: sg.revision,
    config: sg.config,
    matchCount: computeSmartGroupCount(sg.config),
    createdAt: sg.createdAt,
    updatedAt: sg.updatedAt,
  });

  const buildRunSmartGroupPayload = (
    sg: (typeof smartGroups)[number],
    body?: RunSmartGroupRequest
  ): KbSearchPayload => {
    const pred = sg.config.predicate;
    const sortDir: KbSortDirection =
      sg.config.sortDirection === 'asc' ? 'asc' : 'desc';
    return {
      query: pred?.query ?? null,
      databaseId: pred?.databaseId ?? null,
      groupId: pred?.groupId ?? null,
      inboxState: pred?.inboxState ?? null,
      tagNames: pred?.tagNames ?? [],
      fileTypes: pred?.fileTypes ?? [],
      sort: sg.config.sort ?? 'updated_at',
      sortDirection: sortDir,
      limit: body?.limit ?? sg.config.limit ?? 25,
      cursor: body?.cursor ?? null,
    };
  };

  return {
    async listTags(databaseId?: string | null): Promise<KbTagCount[]> {
      const counts = new Map<string, number>();
      for (const record of records) {
        if (databaseId && record.kbDatabaseId !== databaseId) continue;
        for (const tag of record.tags) {
          counts.set(tag, (counts.get(tag) ?? 0) + 1);
        }
      }
      return [...counts].map(([name, recordCount]) => ({
        ...ensureTag(name),
        recordCount,
      }));
    },

    async bootstrap() {
      const groupDtos: KbGroup[] = groups.map((g) => ({
        projectId: g.projectId,
        kbDatabaseId: g.kbDatabaseId,
        name: g.name,
        parentProjectId: g.parentProjectId,
        icon: g.icon,
        isInboxGroup: g.isInboxGroup,
        recordCount: records.filter((r) => r.groupId === g.projectId).length,
        createdAt: g.createdAt,
        updatedAt: g.updatedAt,
      }));
      const payload: KbBootstrapResponse = {
        defaultDatabaseId: DEFAULT_DB_ID,
        databases: [...databases],
        groups: groupDtos,
        smartGroups: smartGroups.map(buildSmartGroupDto),
        inboxCount: records.filter((r) => r.inboxState === 'inbox').length,
      };
      return ok(payload);
    },

    async createDatabase(body: CreateKbDatabaseCommand) {
      const ts = nowIso();
      const db: KbDatabase = {
        id: nextUuid(),
        name: body.name,
        description: body.description ?? '',
        isDefaultInbox: false,
        rootProjectId: nextUuid(),
        userId: FIXTURE_USER_ID,
        teamId: body.teamId ?? null,
        createdAt: ts,
        updatedAt: ts,
      };
      databases.push(db);
      return ok(db);
    },

    async createGroup(body: CreateKbGroupCommand) {
      const ts = nowIso();
      const id = nextUuid();
      groups.push({
        projectId: id,
        kbDatabaseId: body.databaseId,
        name: body.name,
        parentProjectId: body.parentGroupId ?? null,
        icon: body.icon ?? null,
        isInboxGroup: false,
        createdAt: ts,
        updatedAt: ts,
      });
      const dto: KbGroup = {
        projectId: id,
        kbDatabaseId: body.databaseId,
        name: body.name,
        parentProjectId: body.parentGroupId ?? null,
        icon: body.icon ?? null,
        isInboxGroup: false,
        recordCount: 0,
        createdAt: ts,
        updatedAt: ts,
      };
      return ok(dto);
    },

    async createRecord(body: CreateKbRecordCommand) {
      const ts = nowIso();
      const id = nextUuid();
      const fileType = (body.fileType ?? 'txt').toLowerCase();
      const { emlHeaders, extractedText } = extractCreatedRecordContent(
        body,
        fileType
      );

      const targetGroupId = body.groupId ?? null;
      const tags = (body.tags ?? []).map((tag) => ensureTag(tag).name);
      const rec: StoredRecord = {
        id,
        kbDatabaseId: body.databaseId ?? DEFAULT_DB_ID,
        groupId: targetGroupId,
        inboxState: targetGroupId ? 'filed' : 'inbox',
        captureSource: body.captureSource ?? 'upload',
        fileType,
        name:
          body.fileName ??
          body.title ??
          body.subject ??
          `record-${id}.${fileType}`,
        extractedText,
        byteSize: Math.max(extractedText.length, 32),
        contentSha256: `sha256-${id.slice(-12)}`,
        sourceUrl: body.sourceUrl ?? null,
        emlHeaders,
        tags,
        createdAt: ts,
        updatedAt: ts,
      };
      records.unshift(rec);
      return ok(toSummary(rec, ''));
    },

    async getRecord(id: string) {
      const rec = records.find((r) => r.id === id);
      if (!rec) return err(statusError(404));

      const outboundIds = extractUriRefs(rec.extractedText);
      const outboundLinks: KbLink[] = outboundIds
        .map((targetId) =>
          records.find((candidate) => candidate.id === targetId)
        )
        .filter((target): target is StoredRecord => Boolean(target))
        .map((target) => ({
          entityId: target.id,
          entityType: 'document',
          name: target.name,
          fileType: target.fileType,
          uri: `${KB_URI_PREFIX}${target.id}`,
        }));

      const inboundLinks: KbLink[] = records
        .filter(
          (candidate) =>
            candidate.id !== rec.id &&
            extractUriRefs(candidate.extractedText).includes(rec.id)
        )
        .map((source) => ({
          entityId: source.id,
          entityType: 'document',
          name: source.name,
          fileType: source.fileType,
          uri: `${KB_URI_PREFIX}${source.id}`,
        }));

      const recTokens = tokenize(
        `${rec.name} ${rec.extractedText} ${rec.tags.join(' ')}`
      );
      const seeAlso: KbSeeAlsoItem[] = records
        .filter((candidate) => candidate.id !== rec.id)
        .map((candidate) => {
          const candTokens = tokenize(
            `${candidate.name} ${candidate.extractedText} ${candidate.tags.join(' ')}`
          );
          let overlap = 0;
          for (const tok of recTokens) {
            if (candTokens.has(tok)) overlap += 1;
          }
          const sharedTags = candidate.tags.filter((tItem) =>
            rec.tags.includes(tItem)
          ).length;
          const rawScore = Math.min(
            0.98,
            Math.max(
              0.18,
              Number((overlap * 0.12 + sharedTags * 0.25 + 0.18).toFixed(2))
            )
          );
          return {
            id: candidate.id,
            name: candidate.name,
            fileType: candidate.fileType,
            groupId: candidate.groupId,
            groupName: groupNameById(candidate.groupId),
            tags: candidate.tags.map(ensureTag),
            rank: rawScore,
            uri: `${KB_URI_PREFIX}${candidate.id}`,
          };
        })
        .sort((a, b) => b.rank - a.rank)
        .slice(0, 10);

      const detail: KbRecordDetail = {
        id: rec.id,
        kbDatabaseId: rec.kbDatabaseId,
        groupId: rec.groupId,
        groupName: groupNameById(rec.groupId),
        name: rec.name,
        fileType: rec.fileType,
        inboxState: rec.inboxState,
        captureSource: rec.captureSource,
        byteSize: rec.byteSize,
        contentSha256: rec.contentSha256,
        sourceUrl: rec.sourceUrl,
        sourceMeta: null,
        sourceObjectId: rec.sourceObjectId,
        // A quote card is a live document, not a file the library keeps.
        uploaded: rec.sourceObjectId ? false : undefined,
        extractedText: rec.extractedText,
        emlHeaders: rec.emlHeaders,
        tags: rec.tags.map(ensureTag),
        outboundLinks,
        inboundLinks,
        seeAlso,
        uri: `${KB_URI_PREFIX}${rec.id}`,
        createdAt: rec.createdAt,
        updatedAt: rec.updatedAt,
      };
      return ok(detail);
    },

    async updateRecord(id: string, body: UpdateKbRecordCommand) {
      const rec = records.find((r) => r.id === id);
      if (!rec) return err(statusError(404));
      if (body.name !== undefined && body.name !== null) {
        rec.name = body.name;
      }
      if (body.content !== undefined && body.content !== null) {
        rec.extractedText = body.content;
      }
      if (body.clearGroup) {
        rec.groupId = null;
        if (body.inboxState === undefined || body.inboxState === null) {
          rec.inboxState = 'inbox';
        }
      } else if (body.groupId !== undefined && body.groupId !== null) {
        rec.groupId = body.groupId;
      }
      if (body.inboxState !== undefined && body.inboxState !== null) {
        rec.inboxState = body.inboxState;
      }
      rec.updatedAt = nowIso();
      return this.getRecord(id);
    },

    async updateRecordTags(id: string, body: UpdateKbRecordTagsCommand) {
      const rec = records.find((r) => r.id === id);
      if (!rec) return err(statusError(404));
      const nextTags = new Set(rec.tags);
      for (const add of body.add ?? []) {
        nextTags.add(ensureTag(add).name);
      }
      for (const remove of body.remove ?? []) {
        nextTags.delete(remove.trim().toLowerCase());
      }
      rec.tags = [...nextTags];
      rec.updatedAt = nowIso();
      const response: KbTagsResponse = {
        tags: rec.tags.map(ensureTag),
      };
      return ok(response);
    },

    async search(body: KbSearchPayload) {
      const offset = parseOffsetCursor(body.cursor);
      if (offset === null) return err(statusError(400));
      return ok(runSearch(body, offset));
    },

    async createSmartGroup(body: CreateKbSmartGroupPayload) {
      const ts = nowIso();
      const sortDirection: KbSortDirection =
        body.sortDirection === 'asc' ? 'asc' : 'desc';
      const sg = {
        id: nextUuid(),
        name: body.name,
        config: {
          kind: 'kb_smart_group',
          version: 1,
          predicate: body.predicate ?? {},
          sort: body.sort ?? 'updated_at',
          sortDirection,
          limit: body.limit ?? 25,
        },
        revision: 1,
        createdAt: ts,
        updatedAt: ts,
      };
      smartGroups.push(sg);
      return ok(buildSmartGroupDto(sg));
    },

    async updateSmartGroup(id: string, body: UpdateKbSmartGroupPayload) {
      const sg = smartGroups.find((item) => item.id === id);
      if (!sg) return err(statusError(404));
      if (body.name) sg.name = body.name;
      if (body.predicate) sg.config.predicate = body.predicate;
      if (body.sort) sg.config.sort = body.sort;
      if (body.sortDirection) {
        sg.config.sortDirection = body.sortDirection === 'asc' ? 'asc' : 'desc';
      }
      if (typeof body.limit === 'number' && Number.isFinite(body.limit)) {
        sg.config.limit = body.limit;
      }
      sg.revision += 1;
      sg.updatedAt = nowIso();
      return ok(buildSmartGroupDto(sg));
    },

    async deleteSmartGroup(id: string) {
      const idx = smartGroups.findIndex((item) => item.id === id);
      if (idx !== -1) smartGroups.splice(idx, 1);
      return ok(null);
    },

    async runSmartGroup(id: string, body?: RunSmartGroupRequest) {
      const sg = smartGroups.find((item) => item.id === id);
      if (!sg) return err(statusError(404));
      const offset = parseOffsetCursor(body?.cursor);
      if (offset === null) return err(statusError(400));
      const result = runSearch(buildRunSmartGroupPayload(sg, body), offset);
      const out: KbSmartGroupRunResult = {
        smartGroup: buildSmartGroupDto(sg),
        items: result.items,
        totalCount: result.totalCount,
        nextCursor: result.nextCursor,
      };
      return ok(out);
    },
  };
}

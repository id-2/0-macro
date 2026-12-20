import type {
  CaptureSource,
  KbSortDirection,
  KbSortField,
} from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import type { Team } from '../teams/team';
import {
  type CreateKbDatabaseOptions,
  type CreateKbGroupOptions,
  KbDatabase,
  type KbTagSummary,
} from './database';
import { KbGroup } from './group';
import { KbRecord } from './record';
import {
  type KbRecordHit,
  KbSmartGroup,
  type KbSmartGroupExecution,
  type KbSmartGroupFilter,
  serializeSmartGroupPredicate,
} from './smart-group';
import {
  type CreateKbSmartRuleOptions,
  KbSmartRule,
} from './smart-rule';

/** Options for capturing or wrapping a record in the Knowledge Base. */
export interface CaptureKbRecordOptions {
  /** Record title or filename. */
  title?: string;
  /** Explicit filename if distinct from title. */
  fileName?: string;
  /** Normalized file extension (`pdf`, `md`, `png`, `eml`, `txt`, etc.). */
  fileType?: string;
  /** Plain-text or Markdown content. */
  content?: string;
  /** Raw HTML payload (Web Clipper). */
  html?: string;
  /** Base64-encoded binary payload (`pdf`, `png`, `eml`, etc.). */
  contentBase64?: string;
  /** Raw RFC 5322 `.eml` email string. */
  rawEml?: string;
  /** Optional email subject when passed as structured metadata. */
  subject?: string;
  /** Optional email sender when passed as structured metadata. */
  from?: string;
  /** Optional email recipient when passed as structured metadata. */
  to?: string;
  /** Origin URL for Web Clipper captures. */
  sourceUrl?: string;
  /** Provenance capture source. */
  captureSource?: CaptureSource;
  /** Target KB database handle (defaults to Universal Inbox). */
  database?: KbDatabase;
  /** Destination Group handle (when omitted, record lands in Universal Inbox). */
  group?: KbGroup;
  /** Initial tag names to apply immediately. */
  tags?: string[];
  /** Optional 1536-dim embedding vector. */
  embedding?: number[];
  /** Existing Rox Document ID to wrap into the Knowledge Base without re-uploading. */
  documentId?: string;
}

/** Options for searching across accessible Knowledge Base records. */
export interface SearchKbOptions extends KbSmartGroupFilter {
  /** Sort field (`rank`, `updated_at`, `created_at`, `name`). */
  sort?: KbSortField;
  /** Sort direction (`asc` or `desc`). */
  sortDirection?: KbSortDirection;
  /** Page size (`1..=100`, default `25`). */
  limit?: number;
  /** Pagination cursor returned by a previous search call. */
  cursor?: string;
  /** Optional 1536-dim query embedding for hybrid cosine rerank. */
  queryEmbedding?: number[];
}

/** Paginated result from `rox.kb.search(...)`. */
export interface KbSearchPage {
  /** Matched record handles and summary fields. */
  items: KbRecordHit[];
  /** Total accessible matching record count. */
  totalCount: number;
  /** Pagination cursor for the next page, if any. */
  nextCursor?: string;
}

/** Options for creating a saved KB Smart Group. */
export interface CreateKbSmartGroupOptions {
  /** Display name for the Smart Group. */
  name: string;
  /** Filter predicate. */
  predicate?: KbSmartGroupFilter;
  /** Sort column. */
  sort?: KbSortField;
  /** Sort direction. */
  sortDirection?: KbSortDirection;
  /** Default page size (`1..=100`). */
  limit?: number;
  /** Optional team handle to share the Smart Group with. */
  sharedTeam?: Team;
}

/** Bootstrap workspace overview returned by `rox.kb.bootstrap()`. */
export interface KbWorkspaceState {
  /** Caller's default Universal Inbox database handle. */
  defaultDatabase: KbDatabase;
  /** Count of accessible records currently in `inbox` state. */
  inboxCount: number;
  /** Accessible KB databases. */
  databases: KbDatabase[];
  /** Accessible KB Groups across those databases. */
  groups: KbGroup[];
  /** Accessible KB Smart Groups with live batched counts. */
  smartGroups: KbSmartGroup[];
}

const CREATE_DB_KEYS: Record<keyof CreateKbDatabaseOptions, true> = {
  name: true,
  description: true,
  team: true,
};
const CREATE_RECORD_KEYS: Record<keyof CaptureKbRecordOptions, true> = {
  title: true,
  fileName: true,
  fileType: true,
  content: true,
  html: true,
  contentBase64: true,
  rawEml: true,
  subject: true,
  from: true,
  to: true,
  sourceUrl: true,
  captureSource: true,
  database: true,
  group: true,
  tags: true,
  embedding: true,
  documentId: true,
};
const SEARCH_KEYS: Record<keyof SearchKbOptions, true> = {
  query: true,
  database: true,
  group: true,
  inboxState: true,
  fileTypes: true,
  tagNames: true,
  tagOptionIds: true,
  sort: true,
  sortDirection: true,
  limit: true,
  cursor: true,
  queryEmbedding: true,
};
const CREATE_SMART_GROUP_KEYS: Record<keyof CreateKbSmartGroupOptions, true> = {
  name: true,
  predicate: true,
  sort: true,
  sortDirection: true,
  limit: true,
  sharedTeam: true,
};

/**
 * @routing Use when capturing, filing, tagging, classifying, replicating, searching, or automating items across Knowledge Base databases, Groups, Smart Groups, Smart Rules, or `rox://kb/<id>` links; not for editing collaborative Markdown docs (`rox.documents`) or SQL tables (`rox.databases`).
 */
export class KbNamespace {
  constructor(private readonly client: RoxClient) {}

  /**
   * Construct a handle for a KB record by document id or `rox://kb/<id>` URI.
   *
   * @mcp-exclude Sync handle factory; operations accept the id or URI directly.
   */
  record(idOrUri: string): KbRecord {
    return KbRecord.byId(this.client, idOrUri);
  }

  /**
   * Construct a handle for a KB database by id.
   *
   * @mcp-exclude Sync handle factory; operations accept the id directly.
   */
  database(id: string): KbDatabase {
    return KbDatabase.byId(this.client, id);
  }

  /**
   * Construct a handle for a KB Group by id.
   *
   * @mcp-exclude Sync handle factory; operations accept the id directly.
   */
  group(id: string): KbGroup {
    return KbGroup.byId(this.client, id);
  }

  /**
   * Construct a handle for a KB Smart Group by id.
   *
   * @mcp-exclude Sync handle factory; operations accept the id directly.
   */
  smartGroup(id: string): KbSmartGroup {
    return KbSmartGroup.byId(this.client, id);
  }

  /**
   * Construct a handle for a KB Smart Rule by id.
   *
   * @mcp-exclude Sync handle factory; operations accept the id directly.
   */
  smartRule(id: string): KbSmartRule {
    return KbSmartRule.byId(this.client, id);
  }

  /**
   * Bootstrap the caller's Universal Inbox database and return all accessible KB
   * databases, Groups, and Smart Groups with live batched counts.
   *
   * @readonly
   */
  async bootstrap(): Promise<KbWorkspaceState> {
    const boot = unwrap(await this.client.storage.kbBootstrap());
    const databases = boot.databases.map((db) =>
      KbDatabase.fromDto(this.client, db),
    );
    const defaultDatabase =
      databases.find((db) => db.id === boot.defaultDatabaseId) ??
      KbDatabase.byId(this.client, boot.defaultDatabaseId);
    return {
      defaultDatabase,
      inboxCount: boot.inboxCount,
      databases,
      groups: boot.groups.map((group) => KbGroup.fromDto(this.client, group)),
      smartGroups: boot.smartGroups.map((sg) =>
        KbSmartGroup.fromDto(this.client, sg),
      ),
    };
  }

  /**
   * List all tags applied across accessible Knowledge Base records (optionally scoped to a database) with live counts.
   *
   * @readonly
   */
  async tags(database?: KbDatabase): Promise<KbTagSummary[]> {
    const res = unwrap(
      await this.client.storage.kbListTags(
        database ? { query: { databaseId: database.id } } : undefined,
      ),
    );
    return res.tags;
  }

  /**
   * Create a new personal or team-shared Knowledge Base database.
   *
   * @write
   */
  async createDatabase(opts: CreateKbDatabaseOptions): Promise<KbDatabase> {
    rejectUnknownOptions('KbNamespace.createDatabase', opts, CREATE_DB_KEYS);
    const dto = unwrap(
      await this.client.storage.kbCreateDatabase({
        body: {
          name: opts.name,
          description: opts.description,
          teamId: opts.team?.id ?? null,
        },
      }),
    );
    return KbDatabase.fromDto(this.client, dto);
  }

  /**
   * Create a nested Group inside an existing KB database.
   *
   * @write
   */
  async createGroup(
    database: KbDatabase,
    opts: CreateKbGroupOptions,
  ): Promise<KbGroup> {
    return database.createGroup(opts);
  }

  /**
   * Capture or ingest content into the Universal Inbox or a target Group.
   *
   * @write
   */
  async createRecord(opts: CaptureKbRecordOptions): Promise<KbRecord> {
    rejectUnknownOptions('KbNamespace.createRecord', opts, CREATE_RECORD_KEYS);
    const summary = unwrap(
      await this.client.storage.kbCreateRecord({
        body: {
          title: opts.title ?? null,
          fileName: opts.fileName ?? null,
          fileType: opts.fileType ?? null,
          content: opts.content ?? null,
          html: opts.html ?? null,
          contentBase64: opts.contentBase64 ?? null,
          rawEml: opts.rawEml ?? null,
          subject: opts.subject ?? null,
          from: opts.from ?? null,
          to: opts.to ?? null,
          sourceUrl: opts.sourceUrl ?? null,
          captureSource: opts.captureSource ?? null,
          databaseId: opts.database?.id ?? null,
          groupId: opts.group?.id ?? null,
          tags: opts.tags,
          embedding: opts.embedding ?? null,
          documentId: opts.documentId ?? null,
        },
      }),
    );
    return KbRecord.fromSummary(this.client, summary);
  }

  /**
   * Search accessible Knowledge Base records in a single ranked query.
   *
   * @readonly
   */
  async search(opts: SearchKbOptions = {}): Promise<KbSearchPage> {
    rejectUnknownOptions('KbNamespace.search', opts, SEARCH_KEYS);
    const res = unwrap(
      await this.client.storage.kbSearch({
        body: {
          query: opts.query ?? null,
          databaseId: opts.database?.id ?? null,
          groupId: opts.group?.id ?? null,
          inboxState: opts.inboxState ?? null,
          fileTypes: opts.fileTypes,
          tagNames: opts.tagNames,
          tagOptionIds: opts.tagOptionIds,
          sort: opts.sort ?? null,
          sortDirection: opts.sortDirection ?? null,
          limit: opts.limit ?? null,
          cursor: opts.cursor ?? null,
          queryEmbedding: opts.queryEmbedding ?? null,
        },
      }),
    );
    return {
      items: res.items.map((item) => ({
        record: KbRecord.fromSummary(this.client, item),
        uri: item.uri,
        name: item.name,
        fileType: item.fileType,
        inboxState: item.inboxState,
        rank: item.rank,
        snippet: item.snippet,
        group: item.groupId
          ? KbGroup.byId(this.client, item.groupId)
          : undefined,
        tags: item.tags,
      })),
      totalCount: res.totalCount,
      nextCursor: res.nextCursor ?? undefined,
    };
  }

  /**
   * Create a saved Knowledge Base Smart Group backed by `saved_view`.
   *
   * @write
   */
  async createSmartGroup(
    opts: CreateKbSmartGroupOptions,
  ): Promise<KbSmartGroup> {
    rejectUnknownOptions(
      'KbNamespace.createSmartGroup',
      opts,
      CREATE_SMART_GROUP_KEYS,
    );
    const dto = unwrap(
      await this.client.storage.kbCreateSmartGroup({
        body: {
          name: opts.name,
          predicate: serializeSmartGroupPredicate(opts.predicate),
          sort: opts.sort,
          sortDirection: opts.sortDirection,
          limit: opts.limit ?? null,
          sharedTeamId: opts.sharedTeam?.id ?? null,
        },
      }),
    );
    return KbSmartGroup.fromDto(this.client, dto);
  }

  /**
   * Execute a KB Smart Group handle and return matched records.
   *
   * @readonly
   */
  async runSmartGroup(
    smartGroup: KbSmartGroup,
    opts?: { limit?: number; cursor?: string },
  ): Promise<KbSmartGroupExecution> {
    return smartGroup.run(opts);
  }

  /**
   * Create an automated Smart Rule on an existing Knowledge Base database.
   *
   * @write
   */
  async createSmartRule(
    database: KbDatabase,
    opts: CreateKbSmartRuleOptions,
  ): Promise<KbSmartRule> {
    return database.createSmartRule(opts);
  }
}

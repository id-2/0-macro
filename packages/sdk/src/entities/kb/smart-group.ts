import type {
  InboxState,
  KbSmartGroup as KbSmartGroupDto,
  KbSmartGroupPredicate as KbSmartGroupPredicateDto,
  KbSortDirection,
  KbSortField,
} from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { RoxEntity } from '../entity';
import type { KbDatabase } from './database';
import { KbGroup } from './group';
import { KbRecord } from './record';

/** Handle-based predicate accepted when creating or updating a KB Smart Group. */
export interface KbSmartGroupFilter {
  /** Optional full-text query string. */
  query?: string;
  /** Restrict to a specific KB database handle. */
  database?: KbDatabase;
  /** Restrict to a specific Group handle. */
  group?: KbGroup;
  /** Restrict to an inbox triage state. */
  inboxState?: InboxState;
  /** Restrict to normalized file extensions (`["pdf", "eml"]`). */
  fileTypes?: string[];
  /** Restrict to case-insensitive tag names. */
  tagNames?: string[];
  /** Restrict to explicit tag option UUIDs. */
  tagOptionIds?: string[];
}

/** Options for updating a KB Smart Group. */
export interface UpdateKbSmartGroupOptions {
  /** Optional replacement display name. */
  name?: string;
  /** Optional replacement predicate filter. */
  predicate?: KbSmartGroupFilter;
  /** Optional sort column. */
  sort?: KbSortField;
  /** Optional sort direction. */
  sortDirection?: KbSortDirection;
  /** Optional page size (`1..=100`). */
  limit?: number;
  /** Optional optimistic revision guard. */
  revision?: number;
}

/** One matched record returned by a KB search or Smart Group run. */
export interface KbRecordHit {
  /** Live handle to the matched KB record. */
  record: KbRecord;
  /** Canonical `rox://kb/<id>` URI. */
  uri: string;
  /** Title or filename. */
  name: string;
  /** Normalized file extension. */
  fileType: string;
  /** Inbox triage state. */
  inboxState: InboxState;
  /** Deterministic relevance rank (`0.0..=1.0`). */
  rank: number;
  /** Short snippet from extracted text. */
  snippet: string;
  /** Owning Group handle when filed. */
  group?: KbGroup;
  /** Current tags applied to the record. */
  tags: KbRecordSummaryTag[];
}

type KbRecordSummaryTag = {
  optionId: string;
  name: string;
  color?: string | null;
};

/** Paginated result from running a KB Smart Group. */
export interface KbSmartGroupExecution {
  /** Executed Smart Group handle. */
  smartGroup: KbSmartGroup;
  /** Matched record handles and search metadata. */
  items: KbRecordHit[];
  /** Total accessible matching count. */
  totalCount: number;
  /** Pagination cursor for the next page, if any. */
  nextCursor?: string;
}

/** Serialize handle-based Smart Group filter into the API DTO shape. */
export function serializeSmartGroupPredicate(
  predicate?: KbSmartGroupFilter,
): KbSmartGroupPredicateDto | undefined {
  if (!predicate) return undefined;
  return {
    query: predicate.query ?? null,
    databaseId: predicate.database?.id ?? null,
    groupId: predicate.group?.id ?? null,
    inboxState: predicate.inboxState ?? null,
    fileTypes: predicate.fileTypes,
    tagNames: predicate.tagNames,
    tagOptionIds: predicate.tagOptionIds,
  };
}

/** A saved Knowledge Base Smart Group backed by `saved_view`. */
export class KbSmartGroup extends RoxEntity<KbSmartGroupDto> {
  /** A handle to a KB Smart Group by id. Details load on first access. */
  static byId(client: RoxClient, id: string): KbSmartGroup {
    return new KbSmartGroup(client, id);
  }

  /** @internal */
  static fromDto(client: RoxClient, dto: KbSmartGroupDto): KbSmartGroup {
    return new KbSmartGroup(client, dto.id, dto);
  }

  /**
   * The Smart Group's URL in the Rox web app.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/kb?smartGroup=${encodeURIComponent(this.id)}`;
  }

  /** Identity, loaded detail, and {@link webUrl}. */
  override toJSON() {
    return { ...super.toJSON(), url: this.webUrl() };
  }

  protected async fetch(): Promise<KbSmartGroupDto> {
    const boot = unwrap(await this.client.storage.kbBootstrap());
    const found = boot.smartGroups.find((sg) => sg.id === this.id);
    if (!found)
      throw new RoxNotFoundError(`KB smart group not found: ${this.id}`);
    return found;
  }

  /** Display name. */
  readonly name = this.field('name');

  /** Optimistic revision number. */
  readonly revision = this.field('revision');

  /** Stored Smart Group predicate and sort configuration. */
  readonly config = this.field('config');

  /** Live accessible record count matching this Smart Group. */
  readonly matchCount = this.field('matchCount');

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');

  /**
   * Update this Smart Group's name, predicate, sort order, or page limit.
   *
   * @write
   */
  async update(opts: UpdateKbSmartGroupOptions): Promise<KbSmartGroup> {
    const dto = await this.mutate((c) =>
      c.storage.kbUpdateSmartGroup({
        path: { id: this.id },
        body: {
          name: opts.name ?? null,
          predicate: serializeSmartGroupPredicate(opts.predicate) ?? null,
          sort: opts.sort ?? null,
          sortDirection: opts.sortDirection ?? null,
          limit: opts.limit ?? null,
          revision: opts.revision ?? null,
        },
      }),
    );
    this.detail.know(dto);
    return this;
  }

  /**
   * Execute this Smart Group and return matched KB records with live total count.
   *
   * @readonly
   */
  async run(opts?: {
    limit?: number;
    cursor?: string;
  }): Promise<KbSmartGroupExecution> {
    const res = unwrap(
      await this.client.storage.kbRunSmartGroup({
        path: { id: this.id },
        body: {
          limit: opts?.limit ?? null,
          cursor: opts?.cursor ?? null,
        },
      }),
    );
    this.detail.know(res.smartGroup);
    return {
      smartGroup: KbSmartGroup.fromDto(this.client, res.smartGroup),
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
   * Permanently delete this Smart Group.
   *
   * @destructive
   * @idempotent
   */
  async delete(): Promise<void> {
    await this.mutate((c) =>
      c.storage.kbDeleteSmartGroup({ path: { id: this.id } }),
    );
  }
}

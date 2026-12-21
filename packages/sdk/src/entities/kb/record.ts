import type {
  CaptureSource,
  InboxState,
  KbRecordDetail,
  KbRecordSummary,
  KbSeeAlsoItem as KbSeeAlsoDto,
  KbTag,
  TagScope,
} from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { RoxEntity } from '../entity';
import { KbDatabase } from './database';
import { KbGroup } from './group';

/** Related KB record surfaced in the `See Also` panel with its live handle. */
export interface KbSeeAlsoHit {
  /** Related KB record handle. */
  record: KbRecord;
  /** Canonical `rox://kb/<id>` URI. */
  uri: string;
  /** Document title. */
  name: string;
  /** Normalized file extension. */
  fileType: string;
  /** Owning Group handle when filed. */
  group?: KbGroup;
  /** Similarity rank in `0.0..=1.0`. */
  rank: number;
  /** Tags applied to the related record. */
  tags: KbTag[];
}

/** Ranked Group suggestion returned by `record.classify()`. */
export interface KbClassifyGroupHit {
  /** Candidate destination Group handle. */
  group: KbGroup;
  /** Candidate Group display name. */
  groupName: string;
  /** Confidence score in `0.0..=1.0`. */
  score: number;
  /** Signals contributing to the recommendation (`vector_similarity`, `lexical_overlap`, `tag_overlap`, `group_name_match`). */
  reasons: string[];
}

/** Ranked Tag suggestion returned by `record.classify()`. */
export interface KbClassifyTagHit {
  /** Existing Tag option UUID when present in an accessible Tag Set. */
  optionId?: string;
  /** Tag display name. */
  name: string;
  /** Optional hex color. */
  color?: string | null;
  /** Confidence score in `0.0..=1.0`. */
  score: number;
}

/** Auto-filing group and tag recommendations computed by `record.classify()`. */
export interface KbClassifyResult {
  /** Classified record handle. */
  record: KbRecord;
  /** Top ranked destination Groups in the record's KB database. */
  suggestedGroups: KbClassifyGroupHit[];
  /** Top ranked Tags not yet applied to the record. */
  suggestedTags: KbClassifyTagHit[];
}

/** Options for updating a KB record's title, filing Group, triage state, or content. */
export interface UpdateKbRecordOptions {
  /** New record title or filename. */
  name?: string;
  /** Destination Group handle when filing or moving the record. */
  group?: KbGroup;
  /** Set `true` to move back to unfiled Universal Inbox. */
  clearGroup?: boolean;
  /** Updated inbox triage state. */
  inboxState?: InboxState;
  /** Updated text body (re-extracts `@links` and search vector). */
  content?: string;
}

/** Options for updating tags applied to a KB record. */
export interface UpdateKbRecordTagsOptions {
  /** Tag names to add (created in the Tag Set if missing). */
  add?: string[];
  /** Tag names to remove (case-insensitive). */
  remove?: string[];
  /** Explicit tag option UUIDs when replacing assignments. */
  setOptionIds?: string[];
  /** Tag Set scope (`'user'` default or `'team'`). */
  scope?: TagScope;
}

/** A Knowledge Base record with canonical `rox://kb/<id>` item link and provenance. */
export class KbRecord extends RoxEntity<KbRecordDetail> {
  /**
   * Construct a handle from a bare document id or a canonical `rox://kb/<id>` URI.
   * Rejects unsupported legacy schemes (`x-devonthink*`, `x-rox://`).
   */
  static byId(client: RoxClient, idOrUri: string): KbRecord {
    const trimmed = idOrUri.trim();
    if (!trimmed) throw new Error('KB record id must not be empty');

    const lower = trimmed.toLowerCase();
    if (lower.startsWith('x-devonthink') || lower.startsWith('x-rox://')) {
      throw new Error('unsupported URI scheme; only rox://kb/<id> is accepted');
    }

    let resolvedId = trimmed;
    if (lower.startsWith('rox://kb/')) {
      resolvedId =
        trimmed.slice('rox://kb/'.length).split(/[?#]/)[0]?.trim() ?? '';
      if (!resolvedId || resolvedId.includes('/')) {
        throw new Error('invalid rox://kb/<id> URI');
      }
    } else if (trimmed.includes('://')) {
      throw new Error('unsupported URI scheme; only rox://kb/<id> is accepted');
    }

    return new KbRecord(client, resolvedId);
  }

  /** @internal */
  static fromSummary(client: RoxClient, summary: KbRecordSummary): KbRecord {
    return new KbRecord(client, summary.id).withListed({
      id: summary.id,
      uri: summary.uri,
      kbDatabaseId: summary.kbDatabaseId,
      groupId: summary.groupId,
      groupName: summary.groupName,
      replicantGroupIds: summary.replicantGroupIds,
      isReplicant: summary.isReplicant,
      name: summary.name,
      fileType: summary.fileType,
      mimeType: summary.mimeType,
      uploaded: summary.uploaded,
      contentLocation: summary.contentLocation,
      inboxState: summary.inboxState,
      captureSource: summary.captureSource,
      sourceUrl: summary.sourceUrl,
      byteSize: summary.byteSize,
      tags: summary.tags,
      createdAt: summary.createdAt,
      updatedAt: summary.updatedAt,
    });
  }

  /** @internal */
  static fromDetail(client: RoxClient, detail: KbRecordDetail): KbRecord {
    return new KbRecord(client, detail.id, detail);
  }

  /**
   * Canonical item link (`rox://kb/<id>`).
   *
   * @readonly
   */
  uri(): string {
    return `rox://kb/${this.id}`;
  }

  /**
   * Web app URL for opening this record in the Knowledge Base view.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/kb?record=${encodeURIComponent(this.id)}`;
  }

  /** Identity, loaded detail, canonical `rox://kb/<id>` URI, and {@link webUrl}. */
  override toJSON() {
    return { ...super.toJSON(), uri: this.uri(), url: this.webUrl() };
  }

  protected async fetch(): Promise<KbRecordDetail> {
    return unwrap(
      await this.client.storage.kbGetRecord({ path: { id: this.id } }),
    );
  }

  /** Title or filename. */
  readonly name = this.field('name');

  /** Normalized file extension (`pdf`, `md`, `png`, `eml`, `txt`, etc.). */
  readonly fileType = this.field('fileType');

  /** Detected or supplied MIME type (`application/pdf`, `image/png`, `text/markdown`, etc.). */
  readonly mimeType = this.field('mimeType');

  /** True when the raw file blob is stored in content-addressed object storage. */
  readonly uploaded = this.field('uploaded');

  /** Content-addressed blob key (`kb/blobs/<sha256>`) when `uploaded` is true. */
  readonly contentLocation = this.field('contentLocation');

  /** True when this record is replicated into one or more secondary Groups. */
  readonly isReplicant = this.field('isReplicant');

  /** Inbox triage lifecycle state. */
  readonly inboxState = this.field('inboxState');

  /** Capture provenance source. */
  readonly captureSource: () => Promise<CaptureSource> =
    this.field('captureSource');

  /** Origin URL for Web Clipper captures. */
  readonly sourceUrl = this.field('sourceUrl');

  /** Provenance metadata object. */
  readonly sourceMeta = this.field('sourceMeta');

  /** Parsed RFC 5322 email headers for `.eml` items. */
  readonly emlHeaders = this.field('emlHeaders');

  /** Payload byte length. */
  readonly byteSize = this.field('byteSize');

  /** SHA-256 hex digest of captured bytes or text. */
  readonly contentSha256 = this.field('contentSha256');

  /** Extracted plain text indexed for full-text search. */
  readonly extractedText = this.field('extractedText');

  /** Applied Tag Set labels. */
  readonly tags = this.field('tags');

  /** Accessible entities referencing this record (`Backlinks`). */
  readonly inboundLinks = this.field('inboundLinks');

  /** Accessible entities referenced by this record. */
  readonly outboundLinks = this.field('outboundLinks');

  /** Owning KB database handle. */
  readonly database = this.mappedField('kbDatabaseId', (id) =>
    KbDatabase.byId(this.client, id),
  );

  /** Filing Group handle, if filed inside a Group. */
  readonly group = this.mappedField('groupId', (id) =>
    id ? KbGroup.byId(this.client, id) : undefined,
  );

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');

  /**
   * Read secondary Replicant Group handles where this record appears without duplication.
   *
   * @readonly
   */
  async replicantGroups(): Promise<KbGroup[]> {
    const detail = await this.detail.get();
    return (detail.replicantGroupIds ?? []).map((id) =>
      KbGroup.byId(this.client, id),
    );
  }

  /**
   * Read the top 10 related KB records surfaced in the `See Also` panel.
   *
   * @readonly
   */
  async seeAlso(): Promise<KbSeeAlsoHit[]> {
    const detail = await this.detail.get();
    return detail.seeAlso.map((item: KbSeeAlsoDto) => ({
      record: KbRecord.byId(this.client, item.id),
      uri: item.uri,
      name: item.name,
      fileType: item.fileType,
      group: item.groupId ? KbGroup.byId(this.client, item.groupId) : undefined,
      rank: item.rank,
      tags: item.tags,
    }));
  }

  /**
   * Compute ranked destination Group and Tag auto-filing recommendations using lexical, tag, and vector similarity.
   *
   * @readonly
   */
  async classify(): Promise<KbClassifyResult> {
    const res = unwrap(
      await this.client.storage.kbClassifyRecord({ path: { id: this.id } }),
    );
    return {
      record: this,
      suggestedGroups: res.suggestedGroups.map((g) => ({
        group: KbGroup.byId(this.client, g.groupId),
        groupName: g.groupName,
        score: g.score,
        reasons: g.reasons,
      })),
      suggestedTags: res.suggestedTags.map((t) => ({
        optionId: t.optionId ?? undefined,
        name: t.name,
        color: t.color,
        score: t.score,
      })),
    };
  }

  /**
   * Replicate this record into an additional Group in the same Knowledge Base database.
   *
   * @write
   */
  async addReplicant(group: KbGroup): Promise<KbRecordDetail> {
    const detail = await this.mutate((c) =>
      c.storage.kbAddReplicant({
        path: { id: this.id },
        body: { groupId: group.id },
      }),
    );
    this.detail.set(detail);
    return detail;
  }

  /**
   * Remove a secondary Replicant Group membership from this record.
   *
   * @write
   */
  async removeReplicant(group: KbGroup): Promise<KbRecordDetail> {
    const detail = await this.mutate((c) =>
      c.storage.kbRemoveReplicant({
        path: { id: this.id, group_id: group.id },
      }),
    );
    this.detail.set(detail);
    return detail;
  }

  /**
   * Update this record's title, filing Group, triage state, or content.
   *
   * @write
   */
  async update(opts: UpdateKbRecordOptions): Promise<KbRecordDetail> {
    const detail = await this.mutate((c) =>
      c.storage.kbUpdateRecord({
        path: { id: this.id },
        body: {
          name: opts.name ?? null,
          groupId: opts.group?.id ?? null,
          clearGroup: opts.clearGroup ?? false,
          inboxState: opts.inboxState ?? null,
          content: opts.content ?? null,
        },
      }),
    );
    this.detail.set(detail);
    return detail;
  }

  /**
   * Add or remove tags on this record in the user or team Tag Set.
   *
   * @write
   */
  async updateTags(opts: UpdateKbRecordTagsOptions): Promise<KbTag[]> {
    const res = await this.mutate((c) =>
      c.storage.kbUpdateRecordTags({
        path: { id: this.id },
        body: {
          add: opts.add,
          remove: opts.remove,
          setOptionIds: opts.setOptionIds ?? null,
          scope: opts.scope ?? null,
        },
      }),
    );
    return res.tags;
  }
}

import type { KbDatabase as KbDatabaseDto } from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import { RoxEntity } from '../entity';
import { Project } from '../projects/project';
import type { Team } from '../teams/team';
import { User } from '../users/user';
import { KbGroup } from './group';
import {
  CREATE_SMART_RULE_KEYS,
  type CreateKbSmartRuleOptions,
  KbSmartRule,
  serializeSmartRuleActions,
} from './smart-rule';

/** Options for creating a KB database. */
export interface CreateKbDatabaseOptions {
  /** Display name for the database. */
  name: string;
  /** Optional description. */
  description?: string;
  /** Optional team to share the database with. */
  team?: Team;
}

/** Options for creating a Group inside a KB database. */
export interface CreateKbGroupOptions {
  /** Group name. */
  name: string;
  /** Optional parent Group handle when nesting inside a subgroup. */
  parentGroup?: KbGroup;
  /** Optional icon identifier. */
  icon?: string;
}

/** Database-wide tag entry with live record count. */
export interface KbTagSummary {
  /** Representative Tag option UUID. */
  optionId: string;
  /** Tag display name. */
  name: string;
  /** Optional hex color (`#RRGGBB`). */
  color?: string | null;
  /** Live count of accessible records carrying this tag. */
  recordCount: number;
}

const CREATE_GROUP_KEYS: Record<keyof CreateKbGroupOptions, true> = {
  name: true,
  parentGroup: true,
  icon: true,
};

/** A Knowledge Base database container backed by a root Rox Project. */
export class KbDatabase extends RoxEntity<KbDatabaseDto> {
  /** A handle to a KB database by id. Details load on first access. */
  static byId(client: RoxClient, id: string): KbDatabase {
    return new KbDatabase(client, id);
  }

  /** @internal */
  static fromDto(client: RoxClient, dto: KbDatabaseDto): KbDatabase {
    return new KbDatabase(client, dto.id, dto);
  }

  /**
   * The database's URL in the Rox web app.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/kb?database=${encodeURIComponent(this.id)}`;
  }

  /** Identity, loaded detail, and {@link webUrl}. */
  override toJSON() {
    return { ...super.toJSON(), url: this.webUrl() };
  }

  protected async fetch(): Promise<KbDatabaseDto> {
    const boot = unwrap(await this.client.storage.kbBootstrap());
    const found = boot.databases.find((db) => db.id === this.id);
    if (!found) throw new RoxNotFoundError(`KB database not found: ${this.id}`);
    return found;
  }

  /** Database display name. */
  readonly name = this.field('name');

  /** Database description. */
  readonly description = this.field('description');

  /** True when this database is the caller's Universal Inbox database. */
  readonly isDefaultInbox = this.field('isDefaultInbox');

  /** The backing root Rox project handle. */
  readonly rootProject = this.mappedField('rootProjectId', (id) =>
    Project.byId(this.client, id),
  );

  /** Owner user handle. */
  readonly owner = this.mappedField('userId', (id) =>
    User.byId(this.client, id),
  );

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');

  /**
   * Create a nested Group folder inside this Knowledge Base database.
   *
   * @write
   */
  async createGroup(opts: CreateKbGroupOptions): Promise<KbGroup> {
    rejectUnknownOptions('KbDatabase.createGroup', opts, CREATE_GROUP_KEYS);
    const dto = unwrap(
      await this.client.storage.kbCreateGroup({
        body: {
          databaseId: this.id,
          name: opts.name,
          parentGroupId: opts.parentGroup?.id ?? null,
          icon: opts.icon ?? null,
        },
      }),
    );
    return KbGroup.fromDto(this.client, dto);
  }

  /**
   * List all tags applied across accessible records in this database with live counts.
   *
   * @readonly
   */
  async tags(): Promise<KbTagSummary[]> {
    const res = unwrap(
      await this.client.storage.kbListTags({
        query: { databaseId: this.id },
      }),
    );
    return res.tags;
  }

  /**
   * List automated Smart Rules configured on this Knowledge Base database.
   *
   * @readonly
   */
  async smartRules(): Promise<KbSmartRule[]> {
    const res = unwrap(
      await this.client.storage.kbListSmartRules({
        path: { id: this.id },
      }),
    );
    return res.rules.map((dto) => KbSmartRule.fromDto(this.client, dto));
  }

  /**
   * Create an automated Smart Rule on this Knowledge Base database.
   *
   * @write
   */
  async createSmartRule(opts: CreateKbSmartRuleOptions): Promise<KbSmartRule> {
    rejectUnknownOptions(
      'KbDatabase.createSmartRule',
      opts,
      CREATE_SMART_RULE_KEYS,
    );
    const dto = unwrap(
      await this.client.storage.kbCreateSmartRule({
        body: {
          databaseId: this.id,
          name: opts.name,
          enabled: opts.enabled ?? true,
          triggerKind: opts.triggerKind,
          scheduleIntervalMinutes: opts.scheduleIntervalMinutes ?? null,
          filterQuery: opts.filterQuery ?? '',
          actions: serializeSmartRuleActions(opts.actions),
        },
      }),
    );
    return KbSmartRule.fromDto(this.client, dto);
  }
}

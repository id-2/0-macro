import type { KbGroup as KbGroupDto } from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { RoxEntity } from '../entity';
import { KbDatabase } from './database';

/** A Group folder inside a Knowledge Base database. */
export class KbGroup extends RoxEntity<KbGroupDto> {
  /** A handle to a KB Group by id. Details load on first access. */
  static byId(client: RoxClient, id: string): KbGroup {
    return new KbGroup(client, id);
  }

  /** @internal */
  static fromDto(client: RoxClient, dto: KbGroupDto): KbGroup {
    return new KbGroup(client, dto.projectId, dto);
  }

  /**
   * The group's URL in the Rox web app.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/kb?group=${encodeURIComponent(this.id)}`;
  }

  /** Identity, loaded detail, and {@link webUrl}. */
  override toJSON() {
    return { ...super.toJSON(), url: this.webUrl() };
  }

  protected async fetch(): Promise<KbGroupDto> {
    const boot = unwrap(await this.client.storage.kbBootstrap());
    const found = boot.groups.find((group) => group.projectId === this.id);
    if (!found) throw new RoxNotFoundError(`KB group not found: ${this.id}`);
    return found;
  }

  /** Owning KB database handle. */
  readonly database = this.mappedField('kbDatabaseId', (id) =>
    KbDatabase.byId(this.client, id),
  );

  /** Parent KB Group handle, if nested. */
  readonly parentGroup: () => Promise<KbGroup | undefined> = this.mappedField(
    'parentProjectId',
    (id) => (id ? KbGroup.byId(this.client, id) : undefined),
  );

  /** Group display name. */
  readonly name = this.field('name');

  /** Optional icon identifier. */
  readonly icon = this.field('icon');

  /** Whether this group is the Universal Inbox holding group. */
  readonly isInboxGroup = this.field('isInboxGroup');

  /** Number of non-deleted KB records currently filed in this group. */
  readonly recordCount = this.field('recordCount');

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');
}

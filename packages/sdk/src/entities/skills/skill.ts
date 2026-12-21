import type {
  ArchiveRegisteredSkillResponse,
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillScopeKind,
  ToggleRegisteredSkillResponse,
} from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import { RoxEntity } from '../entity';
import { Team } from '../teams/team';
import { User } from '../users/user';
import {
  SkillBinding,
  type SkillBindingTarget,
  serializeBindingTarget,
} from './binding';

/** Options for updating metadata or publishing a new immutable revision on a Skill. */
export interface UpdateRegisteredSkillOptions {
  /** Optional new URL-safe slug. */
  slug?: string;
  /** Optional updated title. */
  title?: string;
  /** Optional updated short description. */
  description?: string;
  /** Optional replacement tag list. */
  tags?: string[];
  /** When provided, appends a new immutable revision with a verified SHA-256 digest. */
  markdownBody?: string;
  /** Optional structured frontmatter metadata stored with a newly published revision. */
  frontmatter?: Record<string, string>;
}

/** Options for toggling a skill's runtime enabled state without restarting sessions. */
export interface ToggleRegisteredSkillOptions {
  /** Desired runtime enabled state (`true` activates immediately, `false` disables immediately). */
  enabled: boolean;
  /** Optional team handle to toggle at the team installation level instead of personal level. */
  team?: Team;
  /** Optional immutable revision UUID to pin on this installation. */
  pinnedRevisionId?: string;
}

/** Options for binding this skill to a Custom Agent, Routine, Teammate, or Project. */
export interface BindRegisteredSkillOptions {
  /** Target entity handle to bind this skill to. */
  target: SkillBindingTarget;
  /** Optional specific revision UUID to pin (defaults to the skill's latest revision). */
  pinnedRevisionId?: string;
  /** Optional expected 64-character hex SHA-256 digest verified before persisting the binding. */
  expectedSha256?: string;
}

const UPDATE_SKILL_KEYS: Record<keyof UpdateRegisteredSkillOptions, true> = {
  slug: true,
  title: true,
  description: true,
  tags: true,
  markdownBody: true,
  frontmatter: true,
};

const TOGGLE_SKILL_KEYS: Record<keyof ToggleRegisteredSkillOptions, true> = {
  enabled: true,
  team: true,
  pinnedRevisionId: true,
};

const BIND_SKILL_KEYS: Record<keyof BindRegisteredSkillOptions, true> = {
  target: true,
  pinnedRevisionId: true,
  expectedSha256: true,
};

/** A versioned starter, personal, team, or extension Skill with SHA-256 revision history. */
export class RegisteredSkill extends RoxEntity<RegisteredSkillDetail> {
  /** Construct a handle for a registered skill by UUID. */
  static byId(client: RoxClient, id: string): RegisteredSkill {
    const trimmed = id.trim();
    if (!trimmed) throw new Error('RegisteredSkill id must not be empty');
    return new RegisteredSkill(client, trimmed);
  }

  /** @internal */
  static fromSummary(
    client: RoxClient,
    summary: RegisteredSkillSummary,
  ): RegisteredSkill {
    return new RegisteredSkill(client, summary.id).withListed({
      id: summary.id,
      slug: summary.slug,
      scopeKind: summary.scopeKind,
      ownerUserId: summary.ownerUserId,
      ownerTeamId: summary.ownerTeamId,
      extensionPackageId: summary.extensionPackageId,
      forkedFromSkillId: summary.forkedFromSkillId,
      title: summary.title,
      description: summary.description,
      tags: summary.tags,
      latestRevisionId: summary.latestRevisionId,
      latestRevisionNumber: summary.latestRevisionNumber,
      latestContentSha256: summary.latestContentSha256,
      enabled: summary.enabled,
      pinnedRevisionId: summary.pinnedRevisionId,
      activeBindingsCount: summary.activeBindingsCount,
      createdAt: summary.createdAt,
      updatedAt: summary.updatedAt,
      archivedAt: summary.archivedAt,
    });
  }

  /** @internal */
  static fromDetail(
    client: RoxClient,
    detail: RegisteredSkillDetail,
  ): RegisteredSkill {
    return new RegisteredSkill(client, detail.id, detail);
  }

  /**
   * Web app URL for opening this skill in the `/skills` workspace.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/skills?skill=${encodeURIComponent(this.id)}`;
  }

  /** Identity, loaded detail, and web workspace URL. */
  override toJSON() {
    return { ...super.toJSON(), url: this.webUrl() };
  }

  protected async fetch(): Promise<RegisteredSkillDetail> {
    return unwrap(
      await this.client.storage.skillsV1Get({ path: { skill_id: this.id } }),
    );
  }

  /** URL-safe slug unique within its active scope. */
  readonly slug = this.field('slug');

  /** Ownership scope (`system`, `personal`, `team`, or `extension`). */
  readonly scopeKind: () => Promise<SkillScopeKind> = this.field('scopeKind');

  /** Owning user handle for `personal` skills. */
  readonly ownerUser = this.mappedField('ownerUserId', (id) =>
    id ? User.byId(this.client, id) : undefined,
  );

  /** Owning team handle for `team` skills. */
  readonly ownerTeam = this.mappedField('ownerTeamId', (id) =>
    id ? Team.byId(this.client, id) : undefined,
  );

  /** Extension package identifier for `extension` skills. */
  readonly extensionPackageId = this.field('extensionPackageId');

  /** Source skill handle when forked from a starter or shared skill. */
  readonly forkedFrom: () => Promise<RegisteredSkill | undefined> =
    this.mappedField(
      'forkedFromSkillId',
      (id): RegisteredSkill | undefined =>
        id ? RegisteredSkill.byId(this.client, id) : undefined,
    );

  /** Human-readable title. */
  readonly title = this.field('title');

  /** Short summary description. */
  readonly description = this.field('description');

  /** Normalized lowercase tags. */
  readonly tags = this.field('tags');

  /** Latest immutable revision UUID. */
  readonly latestRevisionId = this.field('latestRevisionId');

  /** Latest 1-based revision number. */
  readonly latestRevisionNumber = this.field('latestRevisionNumber');

  /** SHA-256 hex digest of the latest revision's markdown body. */
  readonly latestContentSha256 = this.field('latestContentSha256');

  /** Latest revision's full markdown instructions. */
  readonly latestMarkdownBody = this.field('latestMarkdownBody');

  /** Effective runtime enabled state for the caller. */
  readonly enabled = this.field('enabled');

  /** Optional revision UUID pinned by the caller's installation preference. */
  readonly pinnedRevisionId = this.field('pinnedRevisionId');

  /** Count of active target bindings referencing this skill. */
  readonly activeBindingsCount = this.field('activeBindingsCount');

  /** Immutable append-only revision history ordered newest first. */
  readonly revisions = this.field('revisions');

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last metadata or revision update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');

  /** Archive timestamp when soft-deleted. */
  readonly archivedAt = this.field('archivedAt');

  /**
   * Read the active version-pinned bindings referencing this skill.
   *
   * @readonly
   */
  async bindings(): Promise<SkillBinding[]> {
    const detail = await this.detail.get();
    return detail.bindings.map((dto) => SkillBinding.fromDto(this.client, dto));
  }

  /**
   * Update skill metadata or append a new immutable revision with a verified SHA-256 digest.
   *
   * @write
   */
  async update(
    opts: UpdateRegisteredSkillOptions,
  ): Promise<RegisteredSkillDetail> {
    rejectUnknownOptions('RegisteredSkill.update', opts, UPDATE_SKILL_KEYS);
    const detail = await this.mutate((c) =>
      c.storage.skillsV1Update({
        path: { skill_id: this.id },
        body: {
          slug: opts.slug ?? null,
          title: opts.title ?? null,
          description: opts.description ?? null,
          tags: opts.tags ?? null,
          markdownBody: opts.markdownBody ?? null,
          frontmatterJson: opts.frontmatter ?? null,
        },
      }),
    );
    this.detail.set(detail);
    return detail;
  }

  /**
   * Toggle runtime enabled state immediately without restarting active sessions.
   *
   * @write
   */
  async toggle(
    opts: ToggleRegisteredSkillOptions,
  ): Promise<ToggleRegisteredSkillResponse> {
    rejectUnknownOptions('RegisteredSkill.toggle', opts, TOGGLE_SKILL_KEYS);
    return this.mutate((c) =>
      c.storage.skillsV1Toggle({
        path: { skill_id: this.id },
        body: {
          enabled: opts.enabled,
          teamId: opts.team?.id ?? null,
          pinnedRevisionId: opts.pinnedRevisionId ?? null,
        },
      }),
    );
  }

  /**
   * Bind a verified SHA-256 revision of this skill to a Custom Agent, Routine, Teammate, or Project.
   *
   * @write
   */
  async bind(opts: BindRegisteredSkillOptions): Promise<SkillBinding> {
    rejectUnknownOptions('RegisteredSkill.bind', opts, BIND_SKILL_KEYS);
    const serialized = serializeBindingTarget(opts.target);
    const dto = await this.mutate((c) =>
      c.storage.skillsV1CreateBinding({
        body: {
          targetKind: serialized.targetKind,
          targetId: serialized.targetId,
          skillId: this.id,
          pinnedRevisionId: opts.pinnedRevisionId ?? null,
          expectedSha256: opts.expectedSha256 ?? null,
        },
      }),
    );
    return SkillBinding.fromDto(this.client, dto);
  }

  /**
   * Soft-archive this personal or team skill.
   *
   * @destructive
   */
  async archive(): Promise<ArchiveRegisteredSkillResponse> {
    return this.mutate((c) =>
      c.storage.skillsV1Archive({
        path: { skill_id: this.id },
      }),
    );
  }
}

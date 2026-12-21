import type { SkillScopeKind } from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import type { AgentSession } from '../agent-sessions/agent-session';
import type { Team } from '../teams/team';
import {
  SkillBinding,
  type SkillBindingTarget,
  serializeBindingTarget,
} from './binding';
import { SkillSession } from './session';
import { RegisteredSkill } from './skill';

/** Filter options for listing merged starter, personal, team, and extension skills. */
export interface ListRegisteredSkillsOptions {
  /** Filter by ownership scope (`system`, `personal`, `team`, or `extension`). */
  scopeKind?: SkillScopeKind;
  /** Return only skills whose effective runtime `enabled` flag is `true`. */
  enabledOnly?: boolean;
  /** Case-insensitive search substring over title, slug, description, and tags. */
  query?: string;
  /** Exact lowercase tag filter. */
  tag?: string;
  /** Filter team skills for a specific team handle. */
  team?: Team;
  /** Include soft-archived personal and team skills when `true`. */
  includeArchived?: boolean;
}

/** Options for creating a personal or team skill from scratch or forking an existing skill. */
export interface CreateRegisteredSkillOptions {
  /** Optional explicit URL-safe slug; derived from `title` when omitted. */
  slug?: string;
  /** Target ownership scope (`personal` default, or `team` when `ownerTeam` is set). */
  scopeKind?: 'personal' | 'team';
  /** Owning team handle when creating or forking a `team` skill. */
  ownerTeam?: Team;
  /** Optional source skill handle to fork from (starter, personal, team, or extension). */
  forkFrom?: RegisteredSkill;
  /** Skill title (optional when forking; defaults to `<Source Title> (Fork)`). */
  title?: string;
  /** Short summary description (inherits source description when forking if omitted). */
  description?: string;
  /** Tags applied to the skill (inherits source tags when forking if omitted). */
  tags?: string[];
  /** Initial revision 1 markdown instructions (inherits source markdown when forking if omitted). */
  markdownBody?: string;
  /** Optional structured frontmatter metadata stored on revision 1. */
  frontmatter?: Record<string, string>;
}

/** Filter options for listing version-pinned skill bindings. */
export interface ListSkillBindingsOptions {
  /** Filter bindings attached to a specific target entity handle. */
  target?: SkillBindingTarget;
  /** Filter bindings referencing a specific registered skill handle. */
  skill?: RegisteredSkill;
}

/** Options for creating a version-pinned, SHA-256-verified skill binding. */
export interface CreateSkillBindingOptions {
  /** Skill handle to bind. */
  skill: RegisteredSkill;
  /** Target entity handle (Custom Agent, Routine, Teammate, or Project). */
  target: SkillBindingTarget;
  /** Optional specific immutable revision UUID to pin (defaults to latest revision). */
  pinnedRevisionId?: string;
  /** Optional expected 64-character hex SHA-256 digest verified before persisting the binding. */
  expectedSha256?: string;
}

const LIST_SKILLS_KEYS: Record<keyof ListRegisteredSkillsOptions, true> = {
  scopeKind: true,
  enabledOnly: true,
  query: true,
  tag: true,
  team: true,
  includeArchived: true,
};

const CREATE_SKILL_KEYS: Record<keyof CreateRegisteredSkillOptions, true> = {
  slug: true,
  scopeKind: true,
  ownerTeam: true,
  forkFrom: true,
  title: true,
  description: true,
  tags: true,
  markdownBody: true,
  frontmatter: true,
};

const LIST_BINDINGS_KEYS: Record<keyof ListSkillBindingsOptions, true> = {
  target: true,
  skill: true,
};

const CREATE_BINDING_KEYS: Record<keyof CreateSkillBindingOptions, true> = {
  skill: true,
  target: true,
  pinnedRevisionId: true,
  expectedSha256: true,
};

/**
 * @routing Use when listing, reading, creating, forking, toggling, binding, or loading versioned Skills and their durable runtime session state; not for collaborative Markdown documents or Knowledge Base capture records.
 */
export class SkillsNamespace {
  constructor(private readonly client: RoxClient) {}

  /**
   * Construct a handle for a registered skill by UUID.
   *
   * @mcp-exclude Sync handle factory; operations accept the skill reference directly.
   */
  byId(id: string): RegisteredSkill {
    return RegisteredSkill.byId(this.client, id);
  }

  /**
   * Construct a handle for a version-pinned skill binding by UUID.
   *
   * @mcp-exclude Sync handle factory; operations accept the binding reference directly.
   */
  binding(id: string): SkillBinding {
    return SkillBinding.byId(this.client, id);
  }

  /**
   * Construct a handle for a runtime session's durable skill state from an AgentSession handle or session ID.
   *
   * @mcp-exclude Sync handle factory; operations accept the session reference directly.
   */
  session(sessionOrId: AgentSession | string): SkillSession {
    const id = typeof sessionOrId === 'string' ? sessionOrId : sessionOrId.id;
    return SkillSession.byId(this.client, id);
  }

  /**
   * List merged starter, personal, team, and extension skills visible to the caller with effective enabled state.
   *
   * @readonly
   */
  async list(
    opts: ListRegisteredSkillsOptions = {},
  ): Promise<RegisteredSkill[]> {
    rejectUnknownOptions('SkillsNamespace.list', opts, LIST_SKILLS_KEYS);
    const res = unwrap(
      await this.client.storage.skillsV1List({
        query: {
          scopeKind: opts.scopeKind,
          enabledOnly: opts.enabledOnly,
          query: opts.query,
          tag: opts.tag,
          teamId: opts.team?.id,
          includeArchived: opts.includeArchived,
        },
      }),
    );
    return res.items.map((item) =>
      RegisteredSkill.fromSummary(this.client, item),
    );
  }

  /**
   * Create a personal or team skill, or fork an existing starter or shared skill, persisting revision 1 with a verified SHA-256 digest.
   *
   * @write
   */
  async create(opts: CreateRegisteredSkillOptions): Promise<RegisteredSkill> {
    rejectUnknownOptions('SkillsNamespace.create', opts, CREATE_SKILL_KEYS);
    const detail = unwrap(
      await this.client.storage.skillsV1Create({
        body: {
          slug: opts.slug ?? null,
          scopeKind: opts.scopeKind ?? null,
          ownerTeamId: opts.ownerTeam?.id ?? null,
          forkFromSkillId: opts.forkFrom?.id ?? null,
          title: opts.title ?? null,
          description: opts.description ?? null,
          tags: opts.tags ?? null,
          markdownBody: opts.markdownBody ?? null,
          frontmatterJson: opts.frontmatter ?? null,
        },
      }),
    );
    return RegisteredSkill.fromDetail(this.client, detail);
  }

  /**
   * List version-pinned skill bindings filtered by target entity or skill handle.
   *
   * @readonly
   */
  async listBindings(
    opts: ListSkillBindingsOptions = {},
  ): Promise<SkillBinding[]> {
    rejectUnknownOptions(
      'SkillsNamespace.listBindings',
      opts,
      LIST_BINDINGS_KEYS,
    );
    const target = opts.target
      ? serializeBindingTarget(opts.target)
      : undefined;
    const res = unwrap(
      await this.client.storage.skillsV1ListBindings({
        query: {
          targetKind: target?.targetKind,
          targetId: target?.targetId,
          skillId: opts.skill?.id,
        },
      }),
    );
    return res.items.map((item) => SkillBinding.fromDto(this.client, item));
  }

  /**
   * Create a version-pinned, SHA-256-verified binding attaching a skill revision to a Custom Agent, Routine, Teammate, or Project.
   *
   * @write
   */
  async createBinding(opts: CreateSkillBindingOptions): Promise<SkillBinding> {
    rejectUnknownOptions(
      'SkillsNamespace.createBinding',
      opts,
      CREATE_BINDING_KEYS,
    );
    const serialized = serializeBindingTarget(opts.target);
    const dto = unwrap(
      await this.client.storage.skillsV1CreateBinding({
        body: {
          targetKind: serialized.targetKind,
          targetId: serialized.targetId,
          skillId: opts.skill.id,
          pinnedRevisionId: opts.pinnedRevisionId ?? null,
          expectedSha256: opts.expectedSha256 ?? null,
        },
      }),
    );
    return SkillBinding.fromDto(this.client, dto);
  }
}

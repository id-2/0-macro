import type {
  DeleteSkillBindingResponse,
  SkillBindingRecord,
  SkillBindingTargetKind,
} from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { Agent } from '../agents/agent';
import { Bot } from '../bots/bot';
import { RoxEntity } from '../entity';
import { Routine } from '../routines/routine';
import { User } from '../users/user';
import { RegisteredSkill } from './skill';

/** Target entity handle that a versioned skill revision can be bound to. */
export type SkillBindingTarget =
  | {
      /** Bind to a Custom Agent configuration. */
      kind: 'agent';
      /** Target Custom Agent handle. */
      agent: Agent;
    }
  | {
      /** Bind to a Routine. */
      kind: 'routine';
      /** Target Routine handle. */
      routine: Routine;
    }
  | {
      /** Bind to an autonomous teammate, which runs as a bot. */
      kind: 'teammate';
      /** Target teammate bot handle. */
      teammate: Bot;
    };

/** Extract wire `(targetKind, targetId)` from a typed target handle union. */
export function serializeBindingTarget(target: SkillBindingTarget): {
  targetKind: SkillBindingTargetKind;
  targetId: string;
} {
  switch (target.kind) {
    case 'agent':
      return { targetKind: 'agent', targetId: target.agent.id };
    case 'routine':
      return { targetKind: 'routine', targetId: target.routine.id };
    case 'teammate':
      return { targetKind: 'teammate', targetId: target.teammate.id };
  }
}

/** Hydrate a wire `(targetKind, targetId)` pair into a typed SDK entity handle union. */
export function hydrateBindingTarget(
  client: RoxClient,
  targetKind: SkillBindingTargetKind,
  targetId: string,
): SkillBindingTarget {
  switch (targetKind) {
    case 'agent':
      return { kind: 'agent', agent: Agent.byId(client, targetId) };
    case 'routine':
      return { kind: 'routine', routine: Routine.byId(client, targetId) };
    case 'teammate':
      return { kind: 'teammate', teammate: Bot.byId(client, targetId) };
  }
}

/** A version-pinned, SHA-256-verified binding between a Skill revision and a target entity. */
export class SkillBinding extends RoxEntity<SkillBindingRecord> {
  /** Construct a handle for a skill binding by UUID. */
  static byId(client: RoxClient, id: string): SkillBinding {
    const trimmed = id.trim();
    if (!trimmed) throw new Error('SkillBinding id must not be empty');
    return new SkillBinding(client, trimmed);
  }

  /** @internal */
  static fromDto(client: RoxClient, dto: SkillBindingRecord): SkillBinding {
    return new SkillBinding(client, dto.id, dto);
  }

  protected async fetch(): Promise<SkillBindingRecord> {
    const res = unwrap(await this.client.storage.skillsV1ListBindings());
    const found = res.items.find((item) => item.id === this.id);
    if (!found) {
      throw new RoxNotFoundError(`skill binding ${this.id} not found`);
    }
    return found;
  }

  /** Bound target entity kind (`agent`, `routine`, or `teammate`). */
  readonly targetKind = this.field('targetKind');

  /** Bound registered skill handle. */
  readonly skill = this.mappedField('skillId', (id) =>
    RegisteredSkill.byId(this.client, id),
  );

  /** Bound skill slug. */
  readonly skillSlug = this.field('skillSlug');

  /** Bound skill title. */
  readonly skillTitle = this.field('skillTitle');

  /** Pinned immutable revision UUID. */
  readonly pinnedRevisionId = this.field('pinnedRevisionId');

  /** Pinned 1-based revision number. */
  readonly pinnedRevisionNumber = this.field('pinnedRevisionNumber');

  /** Verified 64-character hex SHA-256 digest of the pinned revision. */
  readonly pinnedSha256 = this.field('pinnedSha256');

  /** User handle that created the binding. */
  readonly createdBy = this.mappedField('createdBy', (id) =>
    User.byId(this.client, id),
  );

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /**
   * Resolve the bound target as a typed SDK entity handle.
   *
   * @readonly
   */
  async target(): Promise<SkillBindingTarget> {
    const detail = await this.detail.get();
    return hydrateBindingTarget(
      this.client,
      detail.targetKind,
      detail.targetId,
    );
  }

  /**
   * Remove this version-pinned skill binding.
   *
   * @destructive
   */
  async delete(): Promise<DeleteSkillBindingResponse> {
    return this.mutate((c) =>
      c.storage.skillsV1DeleteBinding({
        path: { binding_id: this.id },
      }),
    );
  }
}

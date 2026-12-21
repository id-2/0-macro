import type { SkillSessionState } from '../../../generated/storage/types.gen';
import { unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import { RoxEntity } from '../entity';
import type { RegisteredSkill } from './skill';

/** Options for durably loading a skill revision into a runtime session. */
export interface LoadSessionSkillOptions {
  /** Registered skill handle to load (provide `skill` or `slug`). */
  skill?: RegisteredSkill;
  /** Skill slug to load when `skill` is omitted. */
  slug?: string;
  /** Optional specific immutable revision UUID to load. */
  revisionId?: string;
}

/** Options for durably unloading a skill from a runtime session. */
export interface UnloadSessionSkillOptions {
  /** Registered skill handle to unload (provide `skill` or `slug`). */
  skill?: RegisteredSkill;
  /** Skill slug to unload when `skill` is omitted. */
  slug?: string;
}

const LOAD_KEYS: Record<keyof LoadSessionSkillOptions, true> = {
  skill: true,
  slug: true,
  revisionId: true,
};

const UNLOAD_KEYS: Record<keyof UnloadSessionSkillOptions, true> = {
  skill: true,
  slug: true,
};

/** Durable skill load/unload journal and effective active skill state for a runtime session. */
export class SkillSession extends RoxEntity<SkillSessionState> {
  /** Construct a handle for a runtime session's durable skill state by session ID. */
  static byId(client: RoxClient, sessionId: string): SkillSession {
    const trimmed = sessionId.trim();
    if (!trimmed) throw new Error('SkillSession id must not be empty');
    return new SkillSession(client, trimmed);
  }

  /** @internal */
  static fromState(client: RoxClient, state: SkillSessionState): SkillSession {
    return new SkillSession(client, state.sessionId, state);
  }

  protected async fetch(): Promise<SkillSessionState> {
    return unwrap(
      await this.client.storage.skillsV1GetSession({
        path: { session_id: this.id },
      }),
    );
  }

  /** Skills currently in `loaded` state after folding the durable journal. */
  readonly loadedSkills = this.field('loadedSkills');

  /** Loaded skills whose live runtime toggle is currently enabled and SHA-256 verified. */
  readonly effectiveSkills = this.field('effectiveSkills');

  /** Chronological durable load and unload journal entries for this session. */
  readonly journal = this.field('journal');

  /**
   * Read the session's current durable loaded and effective skill state.
   *
   * @readonly
   */
  async state(): Promise<SkillSessionState> {
    const current = unwrap(
      await this.client.storage.skillsV1GetSession({
        path: { session_id: this.id },
      }),
    );
    this.detail.set(current);
    return current;
  }

  /**
   * Durably load a skill revision into this runtime session and return the updated state.
   *
   * @write
   */
  async load(opts: LoadSessionSkillOptions): Promise<SkillSessionState> {
    rejectUnknownOptions('SkillSession.load', opts, LOAD_KEYS);
    const updated = await this.mutate((c) =>
      c.storage.skillsV1LoadSessionSkill({
        path: { session_id: this.id },
        body: {
          skillId: opts.skill?.id ?? null,
          slug: opts.slug ?? null,
          revisionId: opts.revisionId ?? null,
        },
      }),
    );
    this.detail.set(updated);
    return updated;
  }

  /**
   * Durably unload a skill from this runtime session and return the updated state.
   *
   * @write
   */
  async unload(opts: UnloadSessionSkillOptions): Promise<SkillSessionState> {
    rejectUnknownOptions('SkillSession.unload', opts, UNLOAD_KEYS);
    const updated = await this.mutate((c) =>
      c.storage.skillsV1UnloadSessionSkill({
        path: { session_id: this.id },
        body: {
          skillId: opts.skill?.id ?? null,
          slug: opts.slug ?? null,
        },
      }),
    );
    this.detail.set(updated);
    return updated;
  }
}

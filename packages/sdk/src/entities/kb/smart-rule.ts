import { match } from 'ts-pattern';
import type {
  KbSmartRuleAction as KbSmartRuleActionDto,
  KbSmartRule as KbSmartRuleDto,
  KbSmartRuleTrigger,
} from '../../../generated/storage/types.gen';
import { RoxNotFoundError, unwrap } from '../../utils';
import type { RoxClient } from '../../utils/client';
import { rejectUnknownOptions } from '../../utils/options';
import { RoxEntity } from '../entity';
import { Routine } from '../routines/routine';
import { KbDatabase } from './database';
import type { KbGroup } from './group';
import { KbRecord } from './record';

/** Handle-based Smart Rule action accepted when creating or updating a KB Smart Rule. */
export type KbSmartRuleActionSpec =
  | {
      /** Apply one or more tag names to the matching record. */
      kind: 'add_tags';
      /** Tag names to add. */
      tags: string[];
    }
  | {
      /** Replicate the matching record into an additional Group in the same database. */
      kind: 'replicate_to_group';
      /** Target Group handle. */
      group: KbGroup;
    }
  | {
      /** Move the matching record into a primary Group in the database (`filed`). */
      kind: 'move_to_group';
      /** Target Group handle. */
      group: KbGroup;
    }
  | {
      /**
       * Start a routine once per rule run that matched one or more records.
       * The routine runs as the rule's creator, who must own it.
       */
      kind: 'run_routine';
      /** Routine handle to start. */
      routine: Routine;
    };

/** Options for creating an automated KB Smart Rule on a database. */
export interface CreateKbSmartRuleOptions {
  /** Rule display name. */
  name: string;
  /** Whether automatic triggers (`on_import`, `on_tag`, `scheduled`) evaluate this rule (`true` default). */
  enabled?: boolean;
  /** Trigger (`'on_import'`, `'on_tag'`, `'scheduled'`, or `'manual'`). */
  triggerKind: KbSmartRuleTrigger;
  /** Minutes between runs (15 to 43200); required for `'scheduled'`, rejected otherwise. */
  scheduleIntervalMinutes?: number;
  /** Filter query expression (`tag:...`, `type:...`, `state:...`, and keyword terms). */
  filterQuery?: string;
  /** Ordered actions executed when a record matches `filterQuery`. */
  actions: KbSmartRuleActionSpec[];
}

/** Options for updating an existing KB Smart Rule. */
export interface UpdateKbSmartRuleOptions {
  /** Replacement display name. */
  name?: string;
  /** Updated enabled state. */
  enabled?: boolean;
  /** Replacement trigger. */
  triggerKind?: KbSmartRuleTrigger;
  /** Replacement run interval in minutes for a `'scheduled'` rule. */
  scheduleIntervalMinutes?: number;
  /** Replacement filter query expression. */
  filterQuery?: string;
  /** Replacement ordered action list. */
  actions?: KbSmartRuleActionSpec[];
}

/** Execution summary returned after running a KB Smart Rule manually. */
export interface KbSmartRuleExecution {
  /** Executed Smart Rule handle. */
  rule: KbSmartRule;
  /** Count of accessible records in the database that matched `filterQuery`. */
  matchedCount: number;
  /** Handles of records modified by the rule's actions. */
  modifiedRecords: KbRecord[];
  /** Routines this run started through `run_routine` actions. */
  startedRoutines: Routine[];
  /** Routines this run could not start; the record actions still applied. */
  failedRoutines: Routine[];
}

export const CREATE_SMART_RULE_KEYS: Record<
  keyof CreateKbSmartRuleOptions,
  true
> = {
  name: true,
  enabled: true,
  triggerKind: true,
  scheduleIntervalMinutes: true,
  filterQuery: true,
  actions: true,
};

const UPDATE_SMART_RULE_KEYS: Record<keyof UpdateKbSmartRuleOptions, true> = {
  name: true,
  enabled: true,
  triggerKind: true,
  scheduleIntervalMinutes: true,
  filterQuery: true,
  actions: true,
};

/** Serialize handle-based Smart Rule actions into the API DTO shape. */
export function serializeSmartRuleActions(
  actions: readonly KbSmartRuleActionSpec[],
): KbSmartRuleActionDto[] {
  return actions.map((action) =>
    match(action)
      .returnType<KbSmartRuleActionDto>()
      .with({ kind: 'add_tags' }, (a) => ({
        kind: 'add_tags',
        tags: [...a.tags],
      }))
      .with({ kind: 'replicate_to_group' }, (a) => ({
        kind: 'replicate_to_group',
        groupId: a.group.id,
      }))
      .with({ kind: 'move_to_group' }, (a) => ({
        kind: 'move_to_group',
        groupId: a.group.id,
      }))
      .with({ kind: 'run_routine' }, (a) => ({
        kind: 'run_routine',
        routineId: a.routine.id,
      }))
      .exhaustive(),
  );
}

/** An automated Knowledge Base Smart Rule that tags, replicates, files, or starts routines for matching records. */
export class KbSmartRule extends RoxEntity<KbSmartRuleDto> {
  /** A handle to a KB Smart Rule by id. Details load on first access. */
  static byId(client: RoxClient, id: string): KbSmartRule {
    return new KbSmartRule(client, id);
  }

  /** @internal */
  static fromDto(client: RoxClient, dto: KbSmartRuleDto): KbSmartRule {
    return new KbSmartRule(client, dto.id, dto);
  }

  /**
   * Web app URL for managing Smart Rules on this rule's database.
   *
   * @readonly
   */
  webUrl(): string {
    return `${this.client.webAppUrl}/kb`;
  }

  /** Identity, loaded detail, and {@link webUrl}. */
  override toJSON() {
    return { ...super.toJSON(), url: this.webUrl() };
  }

  protected async fetch(): Promise<KbSmartRuleDto> {
    const boot = unwrap(await this.client.storage.kbBootstrap());
    for (const db of boot.databases) {
      const res = unwrap(
        await this.client.storage.kbListSmartRules({ path: { id: db.id } }),
      );
      const found = res.rules.find((r) => r.id === this.id);
      if (found) return found;
    }
    throw new RoxNotFoundError(`KB smart rule not found: ${this.id}`);
  }

  /** Display name. */
  readonly name = this.field('name');

  /** Whether automatic triggers evaluate this rule. */
  readonly enabled = this.field('enabled');

  /** Trigger (`on_import`, `on_tag`, `scheduled`, or `manual`). */
  readonly triggerKind = this.field('triggerKind');

  /** Minutes between runs of a `scheduled` rule; `null` for every other trigger. */
  readonly scheduleIntervalMinutes = this.field('scheduleIntervalMinutes');

  /** When an enabled `scheduled` rule runs next (RFC 3339), or `null`. */
  readonly nextRunAt = this.field('nextRunAt');

  /** When a `scheduled` rule last ran (RFC 3339), or `null`. */
  readonly lastRunAt = this.field('lastRunAt');

  /** Filter query expression. */
  readonly filterQuery = this.field('filterQuery');

  /** Raw persisted action payloads. */
  readonly actions = this.field('actions');

  /** Owning KB database handle. */
  readonly database = this.mappedField('databaseId', (id) =>
    KbDatabase.byId(this.client, id),
  );

  /** Creation timestamp (RFC 3339). */
  readonly createdAt = this.field('createdAt');

  /** Last update timestamp (RFC 3339). */
  readonly updatedAt = this.field('updatedAt');

  /**
   * Update this Smart Rule's name, enabled state, trigger, filter query, or actions.
   *
   * @write
   */
  async update(opts: UpdateKbSmartRuleOptions): Promise<KbSmartRule> {
    rejectUnknownOptions('KbSmartRule.update', opts, UPDATE_SMART_RULE_KEYS);
    const dto = await this.mutate((c) =>
      c.storage.kbUpdateSmartRule({
        path: { id: this.id },
        body: {
          name: opts.name ?? null,
          enabled: opts.enabled ?? null,
          triggerKind: opts.triggerKind ?? null,
          scheduleIntervalMinutes: opts.scheduleIntervalMinutes ?? null,
          filterQuery: opts.filterQuery ?? null,
          actions: opts.actions
            ? serializeSmartRuleActions(opts.actions)
            : null,
        },
      }),
    );
    this.detail.know(dto);
    return this;
  }

  /**
   * Manually execute this Smart Rule across all matching records in its database.
   *
   * @write
   */
  async run(): Promise<KbSmartRuleExecution> {
    const res = await this.mutate((c) =>
      c.storage.kbRunSmartRule({ path: { id: this.id } }),
    );
    this.detail.know(res.rule);
    return {
      rule: KbSmartRule.fromDto(this.client, res.rule),
      matchedCount: res.matchedCount,
      modifiedRecords: res.modifiedRecordIds.map((id) =>
        KbRecord.byId(this.client, id),
      ),
      startedRoutines: (res.startedRoutineIds ?? []).map((id) =>
        Routine.byId(this.client, id),
      ),
      failedRoutines: (res.failedRoutineIds ?? []).map((id) =>
        Routine.byId(this.client, id),
      ),
    };
  }

  /**
   * Permanently delete this Smart Rule.
   *
   * @destructive
   * @idempotent
   */
  async delete(): Promise<void> {
    await this.mutate((c) =>
      c.storage.kbDeleteSmartRule({ path: { id: this.id } }),
    );
  }
}

import { z } from 'zod';
import type { ObjectKind } from './object-access';

/**
 * What an agent may read of a kind of the viewer's objects. The server also
 * keeps whether content may go to an external AI model; every agent's model
 * is external and content is refused without that, so here `read_content`
 * means both.
 */
export type AgentReadLevel =
  | 'read_content'
  | 'read_metadata'
  | 'discover'
  | 'hidden';

/** Highest first, as the menu lists them. */
export const READ_LEVELS = [
  'read_content',
  'read_metadata',
  'discover',
  'hidden',
] as const satisfies readonly AgentReadLevel[];

export type ObjectAccessDefault = {
  agentId: string;
  objectKind: ObjectKind;
  level: AgentReadLevel;
};

/** A live grant: what an approved request lets an agent read. */
export type ObjectAccessGrant = {
  id: string;
  agentId: string;
  objectKind: ObjectKind;
  objectId: string;
  taskId: string | null;
  expiresAt: string | null;
};

/** An agent that was refused one of the viewer's objects. */
export type ObjectAccessDenial = {
  id: string;
  agentId: string;
  objectKind: ObjectKind;
  objectId: string;
  reason: 'below_level' | 'outside_task' | 'external_model';
  decidedAt: string;
};

const Kind = z.enum(['email_message', 'document']);

const Default = z
  .object({
    agentId: z.string(),
    objectKind: Kind,
    level: z.enum([
      'hidden',
      'discover',
      'read_metadata',
      'read_content',
      'modify',
    ]),
    externalModel: z.boolean(),
  })
  .transform(({ externalModel, level, ...of }): ObjectAccessDefault => {
    if (level !== 'read_content' && level !== 'modify') return { ...of, level };
    return { ...of, level: externalModel ? 'read_content' : 'read_metadata' };
  });

const Grant = z.object({
  id: z.string(),
  agentId: z.string(),
  objectKind: Kind,
  objectId: z.string(),
  taskId: z.string().nullable(),
  expiresAt: z.string().nullable(),
});

const Denial = z.object({
  id: z.string(),
  agentId: z.string(),
  objectKind: Kind,
  objectId: z.string(),
  reason: z.enum(['below_level', 'outside_task', 'external_model']),
  decidedAt: z.string(),
});

/** Rows that read as `schema`; the others are dropped. */
function rows<T>(schema: z.ZodType<T>, body: unknown): T[] {
  if (!Array.isArray(body)) return [];
  return body.flatMap((row) => {
    const parsed = schema.safeParse(row);
    return parsed.success ? [parsed.data] : [];
  });
}

/**
 * The levels the viewer set. Unlike the lists, one unreadable row fails the
 * read: without it the menu would show an agent as reading everything.
 */
export function decodeDefaults(body: unknown): ObjectAccessDefault[] {
  return z.array(Default).parse(body);
}

export const decodeGrants = (body: unknown): ObjectAccessGrant[] =>
  rows(Grant, body);

export const decodeDenials = (body: unknown): ObjectAccessDenial[] =>
  rows(Denial, body);

/** The level `agentId` has for a kind; unset, it reads what is shared with it. */
export function levelOf(
  defaults: readonly ObjectAccessDefault[],
  agentId: string,
  kind: ObjectKind
): AgentReadLevel {
  const set = defaults.find(
    (row) => row.agentId === agentId && row.objectKind === kind
  );
  return set?.level ?? 'read_content';
}

/** `defaults` with one level replaced. */
export function withLevel(
  defaults: readonly ObjectAccessDefault[],
  set: ObjectAccessDefault
): ObjectAccessDefault[] {
  const others = defaults.filter(
    (row) => row.agentId !== set.agentId || row.objectKind !== set.objectKind
  );
  return [...others, set];
}

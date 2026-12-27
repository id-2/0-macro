import { z } from 'zod';

export type ObjectKind = 'email_message' | 'document';

export type ObjectAccessLevel =
  | 'discover'
  | 'read_metadata'
  | 'read_fragment'
  | 'read_content'
  | 'modify';

/** `{part}` of an email or `{range}` of a document, as the server sends it. */
export type ObjectFragment =
  | { part: 'body' }
  | { part: 'attachment'; attachmentId: string }
  | { range: { start: number; end: number } };

/** An agent's open ask for a level on one of the viewer's objects. */
export type ObjectAccessRequest = {
  id: string;
  agentId: string;
  objectKind: ObjectKind;
  objectId: string;
  level: ObjectAccessLevel;
  fragment: ObjectFragment | null;
  externalModel: boolean;
  taskId: string;
  /** The agent's words; untrusted, shown quoted. */
  reason: string;
  expiresAt: string;
};

const Fragment = z.union([
  z.object({ part: z.literal('body') }).strict(),
  z
    .object({ part: z.literal('attachment'), attachment_id: z.string() })
    .strict()
    .transform((f) => ({
      part: 'attachment' as const,
      attachmentId: f.attachment_id,
    })),
  z
    .object({
      range: z.object({ start: z.number().int(), end: z.number().int() }),
    })
    .strict(),
]);

const OpenRequest = z
  .object({
    id: z.string(),
    agentId: z.string(),
    objectKind: z.enum(['email_message', 'document']),
    objectId: z.string(),
    level: z.enum([
      'discover',
      'read_metadata',
      'read_fragment',
      'read_content',
      'modify',
    ]),
    fragment: Fragment.nullable(),
    externalModel: z.boolean(),
    taskId: z.string(),
    reason: z.string(),
    status: z.literal('open'),
    expiresAt: z.string(),
  })
  .refine((r) => (r.level === 'read_fragment') === (r.fragment !== null));

/** One open request from the list route; `undefined` when it is malformed. */
export function decodeObjectAccessRequest(
  value: unknown
): ObjectAccessRequest | undefined {
  const parsed = OpenRequest.safeParse(value);
  if (!parsed.success) return undefined;
  const { status: _, ...request } = parsed.data;
  return request;
}

/** The open requests the viewer can answer; malformed rows are dropped. */
export function decodeObjectAccessRequests(
  body: unknown
): ObjectAccessRequest[] {
  if (!Array.isArray(body)) return [];
  return body.flatMap((row) => {
    const request = decodeObjectAccessRequest(row);
    return request ? [request] : [];
  });
}

const Answered = z.object({
  id: z.string(),
  status: z.enum(['approved', 'denied']),
});

/** The status an answer to `requestId` left it in. */
export function decodeAnswerStatus(
  body: unknown,
  requestId: string
): { status: string } | undefined {
  const parsed = Answered.safeParse(body);
  if (!parsed.success || parsed.data.id !== requestId) return undefined;
  return { status: parsed.data.status };
}

/** A fragment as a translation key and its values. */
export type FragmentLabel = {
  key: 'fragmentBody' | 'fragmentAttachment' | 'fragmentRange';
  values: Record<string, string | number>;
};

/** The fragment as a translation key and its values. */
export function fragmentLabel(fragment: ObjectFragment): FragmentLabel {
  if ('range' in fragment) {
    const { start, end } = fragment.range;
    return { key: 'fragmentRange', values: { start, end } };
  }
  if (fragment.part === 'attachment')
    return { key: 'fragmentAttachment', values: { id: fragment.attachmentId } };
  return { key: 'fragmentBody', values: {} };
}

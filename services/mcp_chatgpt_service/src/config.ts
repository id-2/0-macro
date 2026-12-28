import { createHash } from 'node:crypto';
import { z } from 'zod';
import { keyBytes } from './person-tokens';

/** The Worker's bindings, as wrangler.jsonc declares them per environment. */
export type Bindings = {
  ENVIRONMENT?: string;
  ROX_ENV?: string;
  RESOURCE_URL?: string;
  AUTHORIZATION_SERVER_URL?: string;
  TOOL_GROUPING?: string;
  EFFECT_POLICY_MODE?: string;
  EFFECT_POLICY_PROFILES?: string;
  ROX_HOSTS?: string;
  OTEL_EXPORTER_OTLP_ENDPOINT?: string;
  DD_API_KEY?: string;
  OPENAI_APPS_CHALLENGE?: string;
  PERSON_TOKEN_KEY?: string;
};

const names = z
  .array(z.string().min(1))
  .refine((values) => new Set(values).size === values.length);
const profile = z.strictObject({
  bearerHash: z
    .base64()
    .length(44)
    .endsWith('=')
    .refine((hash) => atob(hash).length === 32),
  operations: names,
  effects: names.optional(),
  approval: z
    .strictObject({
      channel: z.uuid(),
      key: z.base64().refine((value) => keyBytes(value) !== undefined),
    })
    .optional(),
});
export type Profile = z.output<typeof profile>;

function parseProfiles(value: string, ctx: z.RefinementCtx) {
  try {
    const profiles = z.array(profile).min(1).parse(JSON.parse(value));
    const entries = new Map(profiles.map((entry) => [entry.bearerHash, entry]));
    if (entries.size === profiles.length) return entries;
  } catch {
    // Discard parsing details. The value contains secrets.
  }
  ctx.addIssue({
    code: 'custom',
    message: 'Invalid or duplicate policy profiles',
  });
  return z.NEVER;
}

/** The `EFFECT_POLICY_PROFILES` secret, parsed. */
export const PROFILES = z.string().transform(parseProfiles);

/**
 * A short digest naming a set of profiles, recorded on shadow decisions so a
 * measurement covers one revision. Approval keys are left out; bearer hashes
 * are digests already.
 */
export function profilesRevision(profiles: ReadonlyMap<string, Profile>) {
  const shape = [...profiles.values()].map((entry) => [
    entry.bearerHash,
    entry.operations,
    entry.effects ?? null,
    entry.approval?.channel ?? null,
  ]);
  return createHash('sha256').update(JSON.stringify(shape)).digest('hex').slice(0, 12);
}

const CONFIG = z
  .object({
    /** `deployment.environment` on exported spans. */
    ENVIRONMENT: z.string().min(1),
    /** Which Macro environment the SDK talks to; its hosts come from the SDK. */
    ROX_ENV: z.enum(['local', 'dev', 'prod']),
    /** This server's MCP endpoint, the OAuth resource tokens are issued for. */
    RESOURCE_URL: z.url(),
    /**
     * The OAuth authorization server (the harness's MCP broker), whose public
     * MCP server at `/mcp` also answers MCP Events requests.
     */
    AUTHORIZATION_SERVER_URL: z.url(),
    /** `entity` tools (`documents_read`) or one tool per operation. */
    TOOL_GROUPING: z.enum(['entity', 'method']),
    /** Policy is opt-in. Only the Worker may supply profiles. */
    EFFECT_POLICY_MODE: z.enum(['off', 'shadow', 'enforce']).default('off'),
    EFFECT_POLICY_PROFILES: PROFILES.optional(),
    /** Local only: service hosts of a named local stack, as JSON. */
    ROX_HOSTS: z
      .string()
      .optional()
      .transform((hosts) =>
        hosts
          ? z.record(z.string(), z.url()).parse(JSON.parse(hosts))
          : undefined
      ),
    /**
     * The domain verification token OpenAI's app dashboard issues for this
     * host, served at `/.well-known/openai-apps-challenge`. A secret in each
     * deployed env; unset, the path is a 404.
     */
    OPENAI_APPS_CHALLENGE: z.string().min(1).optional(),
    /**
     * The key person tokens are sealed with (base64, at least 32 bytes): every
     * user id and email a tool returns reaches ChatGPT as a token
     * (`src/person-tokens.ts`). A secret in each deployed env; a local run
     * without one gets a random key per isolate. Changing it voids every token
     * ChatGPT holds.
     */
    PERSON_TOKEN_KEY: z
      .string()
      .optional()
      .refine((secret) => secret === undefined || keyBytes(secret), {
        message: 'PERSON_TOKEN_KEY must be base64 of at least 32 bytes',
      }),
  })
  .refine(
    (config) =>
      config.EFFECT_POLICY_MODE !== 'enforce' || config.EFFECT_POLICY_PROFILES,
    {
      message: 'EFFECT_POLICY_PROFILES is required in enforce mode',
      path: ['EFFECT_POLICY_PROFILES'],
    }
  )
  .refine((config) => config.ROX_ENV === 'local' || config.PERSON_TOKEN_KEY, {
    message: 'PERSON_TOKEN_KEY is required outside local',
    path: ['PERSON_TOKEN_KEY'],
  });

export type Config = z.output<typeof CONFIG>;

/** Parse the bindings; a missing or malformed value fails the request loudly. */
export function parseConfig(bindings: Bindings): Config {
  return CONFIG.parse(bindings);
}

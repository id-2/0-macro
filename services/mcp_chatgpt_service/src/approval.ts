import { Telemetry } from '@rox-one/observability';
import type { Operation, PolicyControl } from '@rox-one/sdk-mcp';
import { z } from 'zod';
import type { Macro } from '../../../packages/sdk/src/macro';
import type { Config, Profile } from './config';
import { keyBytes } from './person-tokens';

export const APPROVAL_META = 'rox/approval';

const receipt = z.strictObject({
  requestId: z.uuid(),
  signature: z.base64().length(44),
});
export type Receipt = z.output<typeof receipt>;

const purge = z.strictObject({
  document: z.uuid(),
  opts: z.strictObject({ permanent: z.literal(true) }),
});

export function purgeTarget(operation: Operation, input: unknown) {
  if (operation.name !== 'Document.delete' || !operation.reviewFingerprint)
    return undefined;
  return purge.safeParse(input).data?.document;
}

type PolicyInput = {
  config: Config;
  profile: Profile | undefined;
  macro: Macro;
  operation: Operation;
  document: string | undefined;
  supplied: unknown;
  pending(value: Receipt): void;
};

export function policyFor(input: PolicyInput): PolicyControl | undefined {
  const { config, profile, operation, document } = input;
  const mode = config.EFFECT_POLICY_MODE;
  if (mode === 'off' || (mode === 'shadow' && !config.EFFECT_POLICY_PROFILES))
    return undefined;
  return {
    mode,
    operations: profile?.operations ?? [],
    effects: profile?.effects,
    confirm: async ({ effects }) => {
      if (
        !profile ||
        !document ||
        !operation.reviewFingerprint ||
        effects.length !== 1 ||
        effects[0] !== 'document.purge'
      )
        return false;
      return confirmPurge(
        input,
        profile,
        operation.reviewFingerprint,
        document
      );
    },
  };
}

async function approvalCall<T>(
  phase: 'request' | 'use',
  call: () => Promise<T>
) {
  return Telemetry.span(
    'mcp_chatgpt.approval',
    { kind: 'client' },
    async (span) => {
      span.setAttr('mcp.approval.phase', phase);
      try {
        const result = await call();
        span.setAttr('mcp.approval.outcome', 'ok');
        return result;
      } catch {
        // Neither the service response nor the request id belongs in a span.
        span.setAttr('mcp.approval.outcome', 'refused');
        return undefined;
      }
    }
  );
}

/**
 * Only this exact branch has a reviewed question and danger. A bare id is
 * insufficient because the approval service checks danger, not SDK inputs.
 */
async function confirmPurge(
  { macro, config, supplied, pending }: PolicyInput,
  profile: Profile,
  fingerprint: string,
  document: string
) {
  const approval = profile.approval;
  if (!approval) return false;
  const secret = keyBytes(approval.key);
  if (!secret) return false;
  const key = await crypto.subtle.importKey(
    'raw',
    secret,
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify']
  );
  const binding = [
    'mcp-purge-v1',
    config.ENVIRONMENT,
    config.ROX_ENV,
    config.RESOURCE_URL,
    config.ROX_HOSTS?.storage,
    profile.bearerHash,
    [...profile.operations].sort(),
    profile.effects ? [...profile.effects].sort() : null,
    approval.channel,
    fingerprint,
    'Document.delete',
    document,
    true,
  ];
  const message = (id: string) =>
    new TextEncoder().encode(JSON.stringify([...binding, id]));
  const sign = async (id: string) => {
    const mac = await crypto.subtle.sign('HMAC', key, message(id));
    return btoa(String.fromCharCode(...new Uint8Array(mac)));
  };

  if (supplied === undefined) {
    // Separate open cards when the profile, reviewed code or target changes.
    const tag = (await sign('purpose')).slice(0, 22);
    const request = await approvalCall('request', () =>
      macro.agentApprovals.request({
        channel: macro.channels.byId(approval.channel),
        danger: 'delete_data',
        purpose: `Permanently delete document ${document}? This cannot be undone. Reference ${tag}`,
      })
    );
    if (request?.danger === 'delete_data' && request.status === 'open') {
      const requestId = z.uuid().parse(request.id);
      pending({ requestId, signature: await sign(requestId) });
    }
    return false;
  }

  const retry = receipt.safeParse(supplied);
  if (!retry.success) return false;
  const { requestId, signature } = retry.data;
  const valid = await crypto.subtle.verify(
    'HMAC',
    key,
    Uint8Array.from(atob(signature), (char) => char.charCodeAt(0)),
    message(requestId)
  );
  if (!valid) return false;
  // Atomic one-use check. A failed delete must never refund this approval.
  const spent = await approvalCall('use', () =>
    macro.agentApprovals.byId(requestId).use('delete_data')
  );
  return (
    spent?.danger === 'delete_data' &&
    spent.status === 'approved' &&
    !!spent.usedAt
  );
}

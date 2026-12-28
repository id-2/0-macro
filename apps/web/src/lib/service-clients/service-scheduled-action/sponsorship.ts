import type { ResultError } from '@core/util/result';

export type SponsorshipPauseReason =
  | 'missing_consent'
  | 'scope_changed'
  | 'consent_revoked'
  | 'consent_expired'
  | 'membership_changed'
  | 'payer_unavailable'
  | 'ceiling_reached';

export type SponsorshipStatus =
  | 'not_required'
  | 'unconfirmed'
  | 'confirmed'
  | 'paused'
  | 'revoked'
  | 'superseded';

export type SponsorshipActionSummary = {
  kind: string;
  title: string;
  target?: string;
  paid: boolean;
};

export type SponsorshipTriggerSummary = {
  kind: string;
  description: string;
  hasConditions: boolean;
};

export type SponsorshipTerm = {
  startsAt: string;
  endsAt?: string;
};

export type SponsorshipView = {
  jobId: string;
  jobName: string;
  configurationRevision: number;
  requiresPaidSponsorship: boolean;
  enabled: boolean;
  status: SponsorshipStatus;
  termsVersion?: number;
  scopeDigest: string;
  termsDigest: string;
  confirmedTermsDigest?: string;
  payerUserId: string;
  payerAccountId?: string;
  membershipGeneration: number;
  confirmedMembershipGeneration?: number;
  teamId?: string;
  actions: SponsorshipActionSummary[];
  triggerConditions: SponsorshipTriggerSummary;
  term: SponsorshipTerm;
  ceilingMicroUsd: number;
  confirmedAt?: string;
  revokedAt?: string;
  pauseReason?: SponsorshipPauseReason;
  pauseReasonMessage?: string;
};

export type ConfirmSponsorshipRequest = {
  ceilingMicroUsd: number;
  endsAt?: string;
  /** The `scopeDigest` of the view the person agrees to. */
  scopeDigest?: string;
};

export type RevokeSponsorshipRequest = {
  reason?: string;
};

export const SPONSORSHIP_ERROR = 'SPONSORSHIP' as const;

/**
 * A paid run refused because its payer hasn't agreed to it, or no longer
 * does. `reason` is a `SponsorshipPauseReason`, or a newer server's code this
 * client doesn't know, whose English `message` still explains it.
 */
export type SponsorshipError = ResultError<typeof SPONSORSHIP_ERROR> & {
  reason: string;
};

export function isSponsorshipError(error: unknown): error is SponsorshipError {
  return (
    typeof error === 'object' &&
    error !== null &&
    'code' in error &&
    error.code === SPONSORSHIP_ERROR &&
    'reason' in error &&
    typeof error.reason === 'string'
  );
}

/** Only the scheduler's sponsorship refusal; other 402s are unrelated. */
export async function readSponsorshipError(
  response: Response
): Promise<SponsorshipError | undefined> {
  if (response.status !== 402) return;
  try {
    const body: unknown = await response.clone().json();
    if (
      typeof body === 'object' &&
      body !== null &&
      'reason' in body &&
      typeof body.reason === 'string' &&
      'error' in body &&
      typeof body.error === 'string'
    ) {
      return {
        code: SPONSORSHIP_ERROR,
        reason: body.reason,
        message: body.error,
      };
    }
  } catch {
    // A malformed or non-JSON payment response is not a sponsorship refusal.
  }
}

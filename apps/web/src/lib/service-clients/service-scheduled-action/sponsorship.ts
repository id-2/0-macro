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
};

export type RevokeSponsorshipRequest = {
  reason?: string;
};

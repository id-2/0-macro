import { createQueryKeys } from '@lukemorales/query-key-factory';

/** Keyed by the viewer's account, sign-in session and team, as the vault is. */
export const agentRequestKeys = createQueryKeys('agentRequests', {
  state: (scope: string, requestId: string) => [scope, requestId],
  approval: (scope: string, requestId: string) => [scope, requestId],
  /** The viewer's open object access requests; no team is involved. */
  objectAccess: (scope: string) => [scope],
  objectAccessDefaults: (scope: string) => [scope],
  objectAccessGrants: (scope: string) => [scope],
  objectAccessDenials: (scope: string) => [scope],
  messageSubject: (scope: string, messageId: string) => [scope, messageId],
});

import { createQueryKeys } from '@lukemorales/query-key-factory';

export const teamKeys = createQueryKeys('team', {
  userTeams: null,
  userInvites: null,
  currentTeam: null,
  currentTeamRead: (readId: string) => [readId],
  acceptInvite: null,
  rejectInvite: null,
  detail: (teamId: string) => [teamId],
  presence: (teamId: string) => [teamId],
  usage: (teamId: string) => [teamId],
  consumption: (teamId: string, from: string, to: string) => [teamId, from, to],
  invites: (teamId: string) => [teamId],
  inviteLink: (teamId: string) => [teamId],
  inviteLinkTeam: (token: string) => [token],
});

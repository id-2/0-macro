import { t } from '@app/lib/i18n';
import { roxIdToEmail, tryRoxId } from '@core/user/roxId';
import { fireAndForget } from '@core/util/fireAndForget';
import { useCurrentTeamQuery } from '@queries/team/teams';
import * as EmailValidator from 'email-validator';
import { type Accessor, createMemo } from 'solid-js';
import type {
  MeetingInvitePerson,
  MeetingTeammatesSource,
} from '../context/meeting-invite';

/** Only teammates from a roster that belongs to the signed-in account. */
export function useMeetingTeammatesSource(
  userId: Accessor<string | undefined>,
  displayName: (userId: string) => string
): MeetingTeammatesSource {
  const query = useCurrentTeamQuery(() => Boolean(userId()));
  const team = () => (query.isSuccess ? query.data : undefined);
  const belongsToViewer = () =>
    Boolean(userId()) &&
    team()?.members.some((member) => member.user_id === userId());

  return {
    people: createMemo(() => {
      const viewerId = tryRoxId(userId() ?? '');
      if (!viewerId || !belongsToViewer()) return [];
      const viewerEmailKey = roxIdToEmail(viewerId).toLowerCase();
      const seen = new Set<string>();
      return (team()?.members ?? []).flatMap(
        (member): MeetingInvitePerson[] => {
          const id = tryRoxId(member.user_id);
          if (!id || id === userId()) return [];
          const email = roxIdToEmail(id);
          const emailKey = email.toLowerCase();
          if (
            emailKey === viewerEmailKey ||
            !EmailValidator.validate(email) ||
            seen.has(emailKey)
          )
            return [];
          seen.add(emailKey);
          return [{ id, email, name: displayName(id) || email }];
        }
      );
    }),
    loading: () => Boolean(userId()) && query.isPending,
    error: () =>
      userId() && (query.isError || (team() && !belongsToViewer()))
        ? t('meetings.teammatesFailed')
        : undefined,
    refresh: () => {
      if (userId()) fireAndForget(query.refetch(), 'meetings');
    },
  };
}

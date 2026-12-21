import { useSchedulesQuery } from '@app/features/routines/queries/schedules';
import { t } from '@app/lib/i18n';
import { useChannelDirectory } from '@core/context/channels';
import { queryClient } from '@queries/client';
import { queryReadyGate } from '@queries/gate';
import type {
  ActionGrant,
  ActionModeSetting,
} from '@service-agent-harness/generated/schemas';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { PermissionsSource } from '../context/bot-profile-context';
import { channelIdOf } from '../core/activity';
import { outcomeOf, read, readOf, send } from './http';
import { botProfileKeys } from './keys';

const HOST = 'agent-harness';

function modesQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.modes(botId).queryKey,
    queryFn: ({ signal }) =>
      read<ActionModeSetting[]>(HOST, `/bots/${botId}/action-modes`, signal),
    refetchOnMount: 'always',
  });
}

function grantsQueryOptions(botId: string) {
  return queryOptions({
    queryKey: botProfileKeys.grants(botId).queryKey,
    queryFn: ({ signal }) =>
      read<ActionGrant[]>(HOST, `/bots/${botId}/action-grants`, signal),
    refetchOnMount: 'always',
  });
}

/** The viewer's channels by id, as `#name`; undefined for one without a name. */
export function useChannelNames() {
  const directory = useChannelDirectory();
  return (id: string) => {
    const channel = directory.channels().find((one) => one.id === id);
    return channel?.name ? `#${channel.name}` : undefined;
  };
}

/** Names whom a permission reaches: the server keeps an email address, or a
 *  place as `kind:id`. */
export function useRecipientNames() {
  const channelName = useChannelNames();

  return (recipient: string) => {
    if (recipient.startsWith('external_chat:'))
      return t('botProfile.externalChat');
    if (recipient.startsWith('web:')) return recipient.slice('web:'.length);
    const channelId = channelIdOf(recipient);
    if (channelId === undefined) return recipient;
    return channelName(channelId) ?? t('botProfile.channelUnnamed');
  };
}

export function usePermissionsSource(
  botId: Accessor<string>
): PermissionsSource {
  const modes = useQuery(() => modesQueryOptions(botId()));
  const grants = useQuery(() => grantsQueryOptions(botId()));
  const automations = useSchedulesQuery(() => true);
  const recipientName = useRecipientNames();
  const automationName = (id: string) =>
    queryReadyGate(automations)
      ? automations.data.find((automation) => automation.id === id)?.name
      : undefined;

  return {
    modes: readOf(modes, (all) => all),
    grants: readOf(grants, (all) =>
      all.map((grant) => ({
        id: grant.id,
        actionType: grant.actionType,
        recipients: grant.recipients.map(recipientName),
        automation: grant.automationId
          ? { name: automationName(grant.automationId) }
          : undefined,
        grantedAt: grant.grantedAt,
      }))
    ),
    setMode: async (actionType, mode) => {
      const id = botId();
      const { queryKey } = modesQueryOptions(id);
      const sent = await send(
        HOST,
        'PUT',
        `/bots/${id}/action-modes/${actionType}`,
        { mode }
      );
      if (sent.ok)
        queryClient.setQueryData(queryKey, (all) =>
          all?.map((setting) =>
            setting.actionType === actionType ? { actionType, mode } : setting
          )
        );
      // Letting the bot act alone also gives it a standing permission.
      await Promise.all([
        queryClient.invalidateQueries({ queryKey }),
        queryClient.invalidateQueries({
          queryKey: botProfileKeys.grants(id).queryKey,
        }),
      ]);
      return outcomeOf(sent);
    },
    revoke: async (grantId) => {
      const id = botId();
      const sent = await send(
        HOST,
        'DELETE',
        `/bots/${id}/action-grants/${grantId}`
      );
      await queryClient.invalidateQueries({
        queryKey: botProfileKeys.grants(id).queryKey,
      });
      return outcomeOf(sent);
    },
  };
}

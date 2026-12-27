import { t } from '@app/lib/i18n';
import { throwOnErr } from '@core/util/result';
import { refreshActiveGraphqlSoupQueries } from '@queries/soup/graphql/active-queries';
import { soupKeys } from '@queries/soup/keys';
import type { patchTeamCrmSettings } from '@service-auth/crm';
import type { PatchTeamCrmSettingsRequest } from '@service-auth/generated/schemas/patchTeamCrmSettingsRequest';
import { invalidateCachedCrmContacts } from '@service-storage/crm-contacts';
import { useMutation } from '@tanstack/solid-query';
import type { CrmQueryDependencies } from './dependencies';
import { inputCanIncludeCrm } from './list-refresh';
export function usePatchTeamCrmSettingsMutation(
  deps: CrmQueryDependencies & {
    patch: typeof patchTeamCrmSettings;
    invalidateTeams(): void;
  }
) {
  return useMutation(
    () => ({
      mutationFn: async (req: PatchTeamCrmSettingsRequest) =>
        await throwOnErr(() => deps.patch(req)),
      onSuccess: async () => {
        await invalidateCachedCrmContacts();
        await Promise.all([
          deps.client.invalidateQueries({ queryKey: soupKeys._def }),
          // Enabling or disabling CRM changes every CRM list, and the cache
          // dropped its contacts.
          refreshActiveGraphqlSoupQueries({ where: inputCanIncludeCrm }),
        ]);
        deps.invalidateTeams();
      },
      onError: (error: Error) => {
        console.error(t('crmExtra.settingsUpdateFailed'), error);
        deps.feedback.failure(t('crmExtra.settingsUpdateFailed'));
      },
    }),
    () => deps.client
  );
}

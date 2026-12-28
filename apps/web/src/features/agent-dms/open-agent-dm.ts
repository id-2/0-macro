import { t } from '@app/lib/i18n';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { toast } from '@core/component/Toast/Toast';
import { useSettingsState } from '@core/constant/SettingsState';
import { isMobile } from '@core/mobile/isMobile';
import {
  currentQueryAccount,
  isCurrentQueryAccount,
} from '@queries/auth/account-scope';
import { useGetOrCreateDirectMessageMutation } from '@queries/channel/get-or-create-dm';

import { onCleanup } from 'solid-js';

/** App navigation adapter for a persona's Message action. */
export function useOpenAgentDm(onFailure?: (botId: string) => void) {
  let latest = 0;
  onCleanup(() => latest++);
  const mutation = useGetOrCreateDirectMessageMutation();
  const { replaceSplit } = useSplitLayout();
  const settings = useSettingsState();

  const open = async (botId: string) => {
    const request = ++latest;
    const account = currentQueryAccount();
    if (!account) return;
    const current = () => request === latest && isCurrentQueryAccount(account);
    try {
      const dm = await mutation.mutateAsync({ recipient_id: `bot|${botId}` });
      if (!current()) return;
      replaceSplit({ content: { type: 'channel', id: dm.channel_id } });
      // On a phone, settings is a sheet over the conversation just opened;
      // elsewhere the conversation took the settings split's place.
      if (isMobile()) settings.closeSettings();
    } catch {
      if (!current()) return;
      toast.failure(t('myBots.openFailed'));
      onFailure?.(botId);
    }
  };

  return { open, pending: () => mutation.isPending };
}

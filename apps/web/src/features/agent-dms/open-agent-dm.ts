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
import { createDmOpener } from './dm-opener';

/** App navigation adapter for a persona's Message action. */
export function useOpenAgentDm(
  onFailure?: (botId: string) => void,
  view?: () => unknown
) {
  const mutation = useGetOrCreateDirectMessageMutation();
  const { replaceSplit } = useSplitLayout();
  const settings = useSettingsState();

  const open = createDmOpener({
    account: currentQueryAccount,
    isCurrent: isCurrentQueryAccount,
    view,
    request: (recipient) => mutation.mutateAsync({ recipient_id: recipient }),
    show(id) {
      replaceSplit({ content: { type: 'channel', id } });
      if (isMobile()) settings.closeSettings();
    },
    failed(botId) {
      toast.failure(t('myBots.openFailed'));
      onFailure?.(botId);
    },
  });

  return { open, pending: () => mutation.isPending };
}

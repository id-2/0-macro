import { routineContent } from '@app/features/routines/routine-navigation';
import { useNavigate } from '@app/lib/split-router';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { useSettingsState } from '@core/constant/SettingsState';
import { fireAndForget } from '@core/util/fireAndForget';
import type { Accessor } from 'solid-js';
import type { ProfileLinks } from '../context/bot-profile-context';
import { botProfilePath } from '../core/route';

/** Where the schedule's and the spend's links lead in the app. */
export function useProfileLinks(botId: Accessor<string>): ProfileLinks {
  const { replaceSplit } = useSplitLayout();
  const { openSettings } = useSettingsState();
  const navigate = useNavigate();

  return {
    openAutomation: (id) => replaceSplit({ content: routineContent(id) }),
    openTab: (tab) =>
      fireAndForget(
        Promise.resolve(
          navigate(botProfilePath(botId(), tab), { replace: true })
        ),
        'bot-profile'
      ),
    openPlans: () => openSettings('Billing'),
  };
}

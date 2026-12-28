import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryReadyGate } from '@queries/gate';
import type {
  HomeWidgetSettings,
  HomeWidgetSettingsPatch,
} from '@service-auth/generated/schemas';
import { createMemo } from 'solid-js';
import { HOME_WIDGET_META_MAP } from './bento/home-widget-catalog';
import type { HomeWidgetId } from './bento/types';
import {
  type WidgetPart,
  WidgetSettings,
} from './bento/widgets/WidgetSettings';
import { useHomeSurface } from './context/home-surface-context';
import { useHomeChat, useHomeNavigation } from './home-navigation';
import {
  useHomeWidgetsQuery,
  useSaveHomeWidgetSettings,
} from './queries/home-widgets';

const ROWS = 5;

/** What the server starts everyone with; shown when it can't be asked. */
const STANDARD_SETTINGS = {
  mail: {
    incoming: true,
    needsReply: true,
    brief: true,
    drafts: true,
    rows: ROWS,
  },
  sessions: { waiting: true, finished: true, nextSteps: true, rows: ROWS },
  tracking: { actions: false, workspace: false },
} satisfies HomeWidgetSettings;

/** The person's widget settings, `undefined` until they are known. */
export function useWidgetSetup() {
  const query = useHomeWidgetsQuery();
  const saved = createMemo(() =>
    queryReadyGate(query) ? query.data.settings : undefined
  );
  return {
    settings: createMemo(
      () => saved() ?? (query.isError ? STANDARD_SETTINGS : undefined)
    ),
    /** The settings shown are the standard ones, not the person's. */
    unavailable: () => query.isError && !saved(),
  };
}

type WidgetSetup = ReturnType<typeof useWidgetSetup>;

/** A widget's settings button, saving each change as it is made. */
export function WidgetSetupButton(props: {
  id: HomeWidgetId;
  setup: WidgetSetup;
  parts: (save: (patch: HomeWidgetSettingsPatch) => void) => WidgetPart[];
  rows: number | undefined;
  onRows: (rows: number) => HomeWidgetSettingsPatch;
}) {
  const surface = useHomeSurface();
  const navigation = useHomeNavigation();
  const chat = useHomeChat();
  const saving = useSaveHomeWidgetSettings();

  const saveOrSay = async (patch: HomeWidgetSettingsPatch) => {
    try {
      await saving.mutateAsync(patch);
    } catch {
      toast.failure(t('homeWidgets.settingsFailed'));
    }
  };
  const save = (patch: HomeWidgetSettingsPatch) => {
    surface.count(props.id, 'configure');
    fireAndForget(saveOrSay(patch), 'home-widget-settings');
  };
  const askAgent = () => {
    const start = chat();
    if (!start) {
      navigation.openSection('agents');
      return;
    }
    const title = t(HOME_WIDGET_META_MAP[props.id].title);
    start(t('homeWidgets.askAgentPrompt', { title }), () =>
      toast.failure(t('homeWidgets.askAgentFailed'))
    );
  };

  return (
    <WidgetSettings
      id={props.id}
      parts={props.parts(save)}
      rows={props.rows ?? ROWS}
      onRows={(rows) => save(props.onRows(rows))}
      tracking={props.setup.settings()?.tracking ?? STANDARD_SETTINGS.tracking}
      onTracking={(tracking) => save({ tracking })}
      unavailable={props.setup.unavailable()}
      onAskAgent={askAgent}
    />
  );
}

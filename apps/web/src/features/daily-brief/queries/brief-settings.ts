import { throwOnErr } from '@core/util/result';
import { queryClient } from '@queries/client';
import { Telemetry } from '@rox-one/observability';
import { authServiceClient } from '@service-auth/client';
import { queryOptions, useMutation, useQuery } from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { BriefSettings, BriefState } from '../core/schedule';
import { dailyBriefKeys } from './keys';

const KEY = dailyBriefKeys.state.queryKey;
const SAVE_KEY = ['dailyBrief', 'saveSettings'];

const fetchBriefState = (): Promise<BriefState> =>
  throwOnErr(() => authServiceClient.getDailyBrief());

const briefStateQueryOptions = () =>
  queryOptions({
    queryKey: KEY,
    queryFn: fetchBriefState,
    staleTime: 60_000,
    // The brief opens with every source when its settings can't be read.
    throwOnError: false,
  });

export const useBriefStateQuery = (enabled: Accessor<boolean> = () => true) =>
  useQuery(() => ({ ...briefStateQueryOptions(), enabled: enabled() }));

const patch = (change: Partial<BriefState>) =>
  queryClient.setQueryData<BriefState>(
    KEY,
    (known) => known && { ...known, ...change }
  );

const saveBriefSettings = (settings: BriefSettings) =>
  Telemetry.span('daily_brief.save_settings', async (span) => {
    span.setAttr('daily_brief.hidden_sources', settings.hiddenSources.length);
    return await throwOnErr(() =>
      authServiceClient.saveDailyBriefSettings({
        ...settings,
        hiddenSources: [...settings.hiddenSources],
      })
    );
  });

const showSettings = async (settings: BriefSettings) => {
  await queryClient.cancelQueries({ queryKey: KEY });
  const previous = queryClient.getQueryData<BriefState>(KEY);
  patch({ settings });
  return { previous };
};

/** Of several quick choices only the last one says what is shown. */
const isLastSave = () => queryClient.isMutating({ mutationKey: SAVE_KEY }) <= 1;

const keepSaved = (settings: BriefSettings) => {
  if (isLastSave()) patch({ settings });
};

const undoSave = (
  _error: Error,
  _settings: BriefSettings,
  shown: { previous: BriefState | undefined } | undefined
) => {
  if (!isLastSave()) return;
  if (shown?.previous) patch({ settings: shown.previous.settings });
  // An earlier choice may have failed too: the server knows which it has.
  return queryClient.invalidateQueries({ queryKey: KEY });
};

const saveBriefSettingsOptions = () => ({
  // One at a time, so the last choice is the one the server keeps.
  scope: { id: 'daily-brief-settings' },
  mutationKey: SAVE_KEY,
  mutationFn: saveBriefSettings,
  onMutate: showSettings,
  onSuccess: keepSaved,
  onError: undoSave,
});

/** Saves the person's choices: shown at once, and undone if the save fails. */
export const useSaveBriefSettings = () => useMutation(saveBriefSettingsOptions);

/** Whether this tab is the one to show the day's brief: the first to ask is. */
export const claimBriefDay = (day: string): Promise<boolean> =>
  Telemetry.span('daily_brief.claim_day', async (span) => {
    const { claimed } = await throwOnErr(() =>
      authServiceClient.markDailyBriefShown({ day })
    );
    span.setAttr('daily_brief.claimed', claimed);
    patch({ lastShownOn: day });
    return claimed;
  });

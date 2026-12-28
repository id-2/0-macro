import { t } from '@app/lib/i18n';
import { Button, Checkbox, Input, ToggleSwitch } from '@ui';
import { createUniqueId, For, Show } from 'solid-js';
import type { BriefSourceId } from '../core/brief';
import {
  type BriefSettings,
  minutesOfTime,
  timeOfMinutes,
  withSource,
} from '../core/schedule';
import { BriefLoading } from './brief-panel';
import { BRIEF_SOURCE_META } from './brief-source-meta';

/** When the brief opens by itself and what it is made of. Saves as it goes. */
export function BriefSettingsForm(props: {
  /** Undefined until they are read; nothing can be changed then. */
  settings: BriefSettings | undefined;
  /** They could not be read. */
  failed: boolean;
  available: readonly BriefSourceId[];
  onChange: (settings: BriefSettings) => void;
  onRetry: () => void;
}) {
  const timeId = createUniqueId();
  const sourcesId = createUniqueId();
  return (
    <Show
      when={props.settings}
      fallback={
        <Show when={props.failed} fallback={<BriefLoading />}>
          <div role="alert" class="flex flex-wrap items-center gap-2 px-2 py-4">
            <span class="text-sm text-ink">
              {t('dailyBrief.settingsFailed')}
            </span>
            <Button variant="secondary" size="xs" onClick={props.onRetry}>
              {t('dailyBrief.retry')}
            </Button>
          </div>
        </Show>
      }
    >
      {(settings) => (
        <div class="flex flex-col gap-5 px-2" data-testid="brief-settings">
          <div class="flex flex-col gap-3">
            <ToggleSwitch
              size="md"
              checked={settings().enabled}
              onChange={(enabled) => props.onChange({ ...settings(), enabled })}
              label={t('dailyBrief.autoOpen')}
            />
            <div class="flex flex-wrap items-center gap-3">
              <label for={timeId} class="text-sm text-ink">
                {t('dailyBrief.showAt')}
              </label>
              <Input
                id={timeId}
                type="time"
                size="field"
                disabled={!settings().enabled}
                value={timeOfMinutes(settings().showAt)}
                onChange={(event) => {
                  const showAt = minutesOfTime(event.currentTarget.value);
                  if (showAt === undefined) {
                    event.currentTarget.value = timeOfMinutes(
                      settings().showAt
                    );
                    return;
                  }
                  props.onChange({ ...settings(), showAt });
                }}
                class="w-32 tabular-nums touch:min-h-11"
              />
            </div>
            <p class="text-xs text-ink-muted">{t('dailyBrief.autoOpenHelp')}</p>
          </div>

          <div
            role="group"
            aria-labelledby={sourcesId}
            class="flex flex-col gap-1"
          >
            <h3 id={sourcesId} class="pb-1 text-sm font-medium text-ink">
              {t('dailyBrief.sources')}
            </h3>
            <For each={props.available}>
              {(source) => (
                <Checkbox
                  checked={!settings().hiddenSources.includes(source)}
                  onChange={(shown) =>
                    props.onChange(withSource(settings(), source, shown))
                  }
                  class="flex min-h-8 items-center gap-2 touch:min-h-11"
                >
                  <Checkbox.Control />
                  <Checkbox.Label class="text-sm text-ink">
                    {t(BRIEF_SOURCE_META[source].title)}
                  </Checkbox.Label>
                </Checkbox>
              )}
            </For>
          </div>
        </div>
      )}
    </Show>
  );
}

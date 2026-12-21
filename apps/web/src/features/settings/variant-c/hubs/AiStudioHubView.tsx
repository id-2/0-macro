import { lazyNamed } from '@core/util/lazyNamed';
import { Match, Suspense, Switch } from 'solid-js';
import { AgentSettings } from '../../AgentSettings';
import { CursorConnectPage } from '../../CursorConnectPage';
import { CodexHarness } from '../../codex/views/CodexHarness';
import { AutoArchiveSetting } from '../../components/auto-archive-setting';
import { CodingPreferencesSetting } from '../../components/coding-preferences-setting';
import { SettingsPage, SettingsScrollStack } from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

const RoutineSettings = lazyNamed(
  () => import('../../../routines/routine-settings'),
  'RoutineSettings'
);

type AiStudioHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 7 · AI-студия: Агенты и коллеги · Машины и компьютеры · Провайдеры (Cursor/Codex) · Рутины и кодинг. */
export function AiStudioHubView(props: AiStudioHubViewProps) {
  const tabs = () => getVisibleSubTabs('ai');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<AgentSettings />}>
          <Match when={props.subTab === 'agents'}>
            <AgentSettings />
          </Match>
          <Match when={props.subTab === 'machines'}>
            <AgentSettings initialSection="runtimes" />
          </Match>
          <Match when={props.subTab === 'providers'}>
            <SettingsScrollStack>
              <CursorConnectPage
                onClose={() => props.onSubTabChange('agents')}
              />
              <SettingsPage
                title="Codex Cloud"
                description="Используйте аккаунт ChatGPT для запуска облачных сессий Codex в Rox."
              >
                <CodexHarness />
              </SettingsPage>
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'routines'}>
            <SettingsScrollStack>
              <Suspense
                fallback={
                  <div
                    role="status"
                    class="p-8 text-center text-sm text-ink-muted"
                  >
                    Загрузка рутин…
                  </div>
                }
              >
                <RoutineSettings />
              </Suspense>
              <div class="mx-auto flex w-full max-w-[960px] flex-col gap-6 px-12 pb-16 @max-[480px]/settings-page:px-4">
                <CodingPreferencesSetting />
                <AutoArchiveSetting />
              </div>
            </SettingsScrollStack>
          </Match>
        </Switch>
      </div>
    </div>
  );
}

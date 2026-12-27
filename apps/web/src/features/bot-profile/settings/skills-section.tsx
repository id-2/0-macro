import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { debounce } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import { Key } from '@solid-primitives/keyed';
import { TextField, ToggleSwitch } from '@ui';
import { createSignal, onCleanup, Show } from 'solid-js';
import { EmptyLine, Loaded } from '../components/loaded';
import {
  type SkillsSource,
  useBotProfile,
} from '../context/bot-profile-context';
import type { BotSkill } from '../core/skills';
import type { ProfileTabProps } from '../views/shared/tabs';

const SEARCH_DELAY_MS = 250;

function SkillRow(props: { skill: BotSkill; source: SkillsSource }) {
  // What was just chosen, until the server's answer is read.
  const [chosen, setChosen] = createSignal<boolean>();

  const change = async (enabled: boolean) => {
    setChosen(enabled);
    const outcome = await props.source.setEnabled(props.skill.id, enabled);
    setChosen(undefined);
    if (!outcome.ok) toast.failure(t('botProfile.saveFailed'));
  };

  return (
    <SettingsRow
      label={props.skill.name}
      description={
        props.skill.description ??
        (props.skill.builtIn ? t('botProfile.skillBuiltIn') : undefined)
      }
    >
      <ToggleSwitch
        size="md"
        label={props.skill.name}
        labelClass="sr-only"
        checked={chosen() ?? props.skill.enabled}
        disabled={chosen() !== undefined}
        onChange={(enabled) => fireAndForget(change(enabled), 'bot-profile')}
      />
    </SettingsRow>
  );
}

/** The owner's skills, each with this bot's own switch. */
export function SkillsSection(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const [typed, setTyped] = createSignal('');
  const [search, setSearch] = createSignal('');
  const searchSoon = debounce(setSearch, SEARCH_DELAY_MS);
  onCleanup(() => searchSoon.clear());
  const source = capabilities.skills(() => props.bot.id, search);

  return (
    <SettingsSection
      title={t('botProfile.skills')}
      description={t('botProfile.skillsDescription')}
    >
      <TextField
        value={typed()}
        onChange={(value: string) => {
          setTyped(value);
          searchSoon(value.trim());
        }}
      >
        <TextField.Label class="sr-only">
          {t('botProfile.skillsSearch')}
        </TextField.Label>
        <TextField.Input
          type="search"
          placeholder={t('botProfile.skillsSearch')}
        />
      </TextField>
      <Loaded
        read={source.skills}
        label={t('botProfile.skillsLoading')}
        rows={3}
        control="toggle"
      >
        {(skills) => (
          <Show
            when={skills().length > 0}
            fallback={
              <EmptyLine>
                {search()
                  ? t('botProfile.skillsNoMatches')
                  : t('botProfile.skillsEmpty')}
              </EmptyLine>
            }
          >
            <div class="max-h-120 overflow-y-auto">
              <SettingsCard class="mx-0">
                <Key each={skills()} by="id">
                  {(skill) => <SkillRow skill={skill()} source={source} />}
                </Key>
              </SettingsCard>
            </div>
          </Show>
        )}
      </Loaded>
    </SettingsSection>
  );
}

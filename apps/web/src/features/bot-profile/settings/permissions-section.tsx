import { SettingsSelect } from '@app/features/settings/components/settings-select';
import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { EmptyLine, Loaded } from '../components/loaded';
import {
  type PermissionsSource,
  useBotProfile,
} from '../context/bot-profile-context';
import {
  ACTION_MODES,
  type ActionMode,
  type ActionType,
  type Grant,
  HARD_ACTIONS,
  type ModeSetting,
} from '../core/permissions';
import { createChange } from '../primitives/lifecycle';
import type { ProfileTabProps } from '../views/shared/tabs';

/** Types aimed at people: acting alone reaches only the owner's addresses. */
const REACHES_PEOPLE: ReadonlySet<ActionType> = new Set([
  'send_email',
  'send_message',
  'change_calendar',
]);

/** What a mode's name leaves out, for this type of action. */
function modeNote(type: ActionType, mode: ActionMode): string | undefined {
  if (mode !== 'do_it' && mode !== 'do_if_asked') return undefined;
  if (type === 'start_work') return t('botProfile.startWorkAsks');
  if (type === 'edit_workspace') return t('botProfile.skillsAsk');
  if (mode === 'do_it') {
    if (type === 'read') return t('botProfile.websitesAsk');
    return REACHES_PEOPLE.has(type)
      ? t('botProfile.doItReachesYou')
      : undefined;
  }
  return REACHES_PEOPLE.has(type) || type === 'share_access'
    ? t('botProfile.doIfAskedReachesYou')
    : t('botProfile.doIfAskedMeans');
}

function ModeRow(props: { setting: ModeSetting; source: PermissionsSource }) {
  // What was just chosen, until the server's answer is read.
  const [chosen, setChosen] = createSignal<ActionMode>();
  const mode = () => chosen() ?? props.setting.mode;
  const action = () => t(`botProfile.action_${props.setting.actionType}`);
  const options = () =>
    ACTION_MODES.map((id) => ({ id, name: t(`botProfile.mode_${id}`) }));

  const change = async (id: string) => {
    const next = ACTION_MODES.find((candidate) => candidate === id);
    if (!next || next === mode()) return;
    setChosen(next);
    const outcome = await props.source.setMode(props.setting.actionType, next);
    setChosen(undefined);
    if (!outcome.ok) toast.failure(t('botProfile.saveFailed'));
  };

  return (
    <SettingsRow
      stackOnNarrow
      label={action()}
      description={modeNote(props.setting.actionType, mode())}
    >
      <SettingsSelect
        class="w-56 max-w-full"
        label={t('botProfile.modeFor', { action: action() })}
        options={options()}
        value={mode()}
        disabled={chosen() !== undefined}
        onChange={(id) => fireAndForget(change(id), 'bot-profile')}
      />
    </SettingsRow>
  );
}

/** Types a permission limits to certain people. */
function namesPeople(type: ActionType): boolean {
  return (
    REACHES_PEOPLE.has(type) ||
    type === 'share_access' ||
    type === 'manage_people'
  );
}

function grantReach(grant: Grant): string {
  const recipients = grant.recipients.join(', ');
  const sites = grant.sites?.join(', ');
  if (sites || !namesPeople(grant.actionType)) {
    const who = grant.automation
      ? t('botProfile.grantAutomationAlone', {
          name: grant.automation.name ?? t('botProfile.grantAutomationUnnamed'),
        })
      : t('botProfile.grantOwnAlone');
    return sites ? `${who} · ${t('botProfile.requestSites', { sites })}` : who;
  }
  if (!grant.automation)
    return recipients
      ? t('botProfile.grantOwnTo', { recipients })
      : t('botProfile.grantOwn');

  const name = grant.automation.name ?? t('botProfile.grantAutomationUnnamed');
  return recipients
    ? t('botProfile.grantAutomationTo', { name, recipients })
    : t('botProfile.grantAutomation', { name });
}

function GrantRow(props: { grant: Grant; source: PermissionsSource }) {
  const change = createChange();
  const action = () => t(`botProfile.action_${props.grant.actionType}`);
  const revoke = async () => {
    const outcome = await change.run(() => props.source.revoke(props.grant.id));
    if (outcome && !outcome.ok)
      toast.failure(t('botProfile.grantRevokeFailed'));
  };

  return (
    <SettingsRow label={action()} description={grantReach(props.grant)}>
      <Button
        size="sm"
        variant="ghost"
        disabled={change.pending()}
        aria-label={t('botProfile.grantRevokeNamed', { action: action() })}
        onClick={() => fireAndForget(revoke(), 'bot-profile')}
      >
        {t('botProfile.grantRevoke')}
      </Button>
    </SettingsRow>
  );
}

/** How far the bot goes alone in each type of action, what it never does, and
 *  the standing permissions it was given. */
export function PermissionsSection(props: ProfileTabProps) {
  const { capabilities } = useBotProfile();
  const source = capabilities.permissions(() => props.bot.id);

  return (
    <>
      <SettingsSection
        title={t('botProfile.modes')}
        description={t('botProfile.modesDescription')}
      >
        <Loaded
          read={source.modes}
          label={t('botProfile.modesLoading')}
          rows={5}
          control="button"
        >
          {(modes) => (
            <SettingsCard>
              <Key each={modes()} by="actionType">
                {(setting) => <ModeRow setting={setting()} source={source} />}
              </Key>
            </SettingsCard>
          )}
        </Loaded>
      </SettingsSection>

      <SettingsSection
        title={t('botProfile.hard')}
        description={t('botProfile.hardDescription')}
      >
        <SettingsCard>
          <For each={HARD_ACTIONS}>
            {(action) => (
              <SettingsRow stackOnNarrow label={t(`botProfile.hard_${action}`)}>
                <span class="text-sm text-ink-muted">
                  {t('botProfile.mode_hand_over')}
                </span>
              </SettingsRow>
            )}
          </For>
        </SettingsCard>
      </SettingsSection>

      <SettingsSection
        title={t('botProfile.grants')}
        description={t('botProfile.grantsDescription')}
      >
        <Loaded
          read={source.grants}
          label={t('botProfile.grantsLoading')}
          control="button"
        >
          {(grants) => (
            <Show
              when={grants().length > 0}
              fallback={<EmptyLine>{t('botProfile.grantsEmpty')}</EmptyLine>}
            >
              <SettingsCard>
                <Key each={grants()} by="id">
                  {(grant) => <GrantRow grant={grant()} source={source} />}
                </Key>
              </SettingsCard>
            </Show>
          )}
        </Loaded>
      </SettingsSection>
    </>
  );
}

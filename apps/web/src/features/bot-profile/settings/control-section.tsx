import {
  SettingsCard,
  SettingsRow,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, ConfirmDialog } from '@ui';
import { createSignal, Match, Show, Switch } from 'solid-js';
import { LoadFailed } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import type { ProfileTabProps } from '../views/shared/tabs';

/** What the bot takes with it, counted as the dialog opens. */
function DeleteSummary(props: { botId: string }) {
  const { capabilities } = useBotProfile();
  const belongings = capabilities.belongings(() => props.botId);

  return (
    <div class="grid gap-2">
      <Switch fallback={<p role="status">{t('botProfile.deleteCounting')}</p>}>
        <Match when={belongings.data()}>
          {(counts) => (
            <>
              <p>{t('botProfile.deleteTakes')}</p>
              <ul class="list-disc pl-5 text-ink">
                <li>
                  {t('botProfile.deleteAutomations', {
                    count: counts().automations,
                  })}
                </li>
                <li>
                  {t('botProfile.deleteLogins', { count: counts().logins })}
                </li>
                <li>
                  {t('botProfile.deleteMemories', {
                    count: counts().memories,
                  })}
                </li>
              </ul>
            </>
          )}
        </Match>
        <Match when={belongings.status() === 'failed'}>
          <LoadFailed
            message={t('botProfile.deleteCountFailed')}
            onRetry={() => belongings.retry()}
          />
        </Match>
      </Switch>
      <p>{t('botProfile.deleteKeeps')}</p>
    </div>
  );
}

/** Pausing, resuming and deleting the bot. */
export function ControlSection(props: ProfileTabProps) {
  const [confirming, setConfirming] = createSignal(false);
  let deleteButton: HTMLButtonElement | undefined;

  return (
    <SettingsSection title={t('botProfile.control')}>
      <SettingsCard>
        <SettingsRow
          stackOnNarrow
          label={t('botProfile.pauseLabel')}
          description={t('botProfile.pauseDescription')}
        >
          <Show
            when={props.bot.pausedAt}
            fallback={
              <Button
                size="sm"
                variant="secondary"
                disabled={props.pause.pending()}
                onClick={() =>
                  fireAndForget(props.pause.pause(), 'bot-profile')
                }
              >
                {props.pause.pending()
                  ? t('botProfile.pausing')
                  : t('botProfile.pause')}
              </Button>
            }
          >
            <Button
              size="sm"
              variant="secondary"
              disabled={props.pause.pending()}
              onClick={() => fireAndForget(props.pause.resume(), 'bot-profile')}
            >
              {props.pause.pending()
                ? t('botProfile.resuming')
                : t('botProfile.resume')}
            </Button>
          </Show>
        </SettingsRow>
        <SettingsRow
          stackOnNarrow
          label={t('botProfile.deleteLabel')}
          description={t('botProfile.deleteDescription')}
        >
          <Button
            ref={(element: HTMLButtonElement) => {
              deleteButton = element;
            }}
            size="sm"
            variant="danger"
            onClick={() => setConfirming(true)}
          >
            {t('botProfile.delete')}
          </Button>
        </SettingsRow>
      </SettingsCard>
      <ConfirmDialog
        open={confirming()}
        onOpenChange={setConfirming}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          deleteButton?.focus();
        }}
        title={t('botProfile.deleteTitle', { name: props.bot.name })}
        tone="danger"
        confirmLabel={t('botProfile.deleteConfirm')}
        cancelLabel={t('common.cancel')}
        onConfirm={() => {
          setConfirming(false);
          fireAndForget(props.deletion.start(props.bot.name), 'bot-profile');
        }}
      >
        <DeleteSummary botId={props.bot.id} />
      </ConfirmDialog>
    </SettingsSection>
  );
}

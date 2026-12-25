import { t } from '@app/lib/i18n';
import { SERVER_HOSTS } from '@core/constant/servers';
import { createMemo, createSignal, For, Show, untrack } from 'solid-js';
import { match } from 'ts-pattern';
import { SettingsSelect } from '../../settings/components/settings-select';
import { SettingsRow } from '../../settings/primitives';
import type { MailImportOrigin } from '../core/mail-import';
import {
  MAIL_SOURCE_PRESETS,
  type MailSourceInvalid,
  type MailSourceProvider,
  mailCatchUpRun,
  mailSourcePlan,
  parseMailSourceScope,
} from '../core/mail-import-source';

function invalidText(invalid: MailSourceInvalid): string {
  return match(invalid)
    .with('host', () => t('mailImport.sourceInvalidHost'))
    .with('port', () => t('mailImport.sourceInvalidPort'))
    .with('username', () => t('mailImport.sourceInvalidUsername'))
    .with('scope', () => t('mailImport.sourceInvalidScope'))
    .exhaustive();
}

/**
 * Source step for Gmail, Outlook and other IMAP servers. The owner's computer
 * reads the source with an app password kept in a private local file; this
 * screen only prepares the commands. Provider sign-in is not offered until a
 * provider app is configured. With `catchUp`, the commands import only what
 * the source received since earlier imports into the same inbox.
 */
export function MailSourceStep(props: {
  targetLinkId: string;
  catchUp?: MailImportOrigin;
}) {
  const [provider, setProvider] = createSignal<MailSourceProvider>(
    untrack(() => props.catchUp) ?? 'gmail'
  );
  // One mounted step is one catch-up; its commands stay the same on a rerun.
  const run = mailCatchUpRun(new Date());
  const [host, setHost] = createSignal('');
  const [port, setPort] = createSignal('993');
  const [username, setUsername] = createSignal('');
  const [scope, setScope] = createSignal('');
  const plan = createMemo(() =>
    mailSourcePlan(
      {
        provider: provider(),
        host: host().trim(),
        port: Number(port()),
        username: username(),
        scope: parseMailSourceScope(scope()),
      },
      {
        linkId: props.targetLinkId,
        apiBase: SERVER_HOSTS['email-service'],
        catchUp: props.catchUp && run,
      }
    )
  );
  const ready = () => {
    const value = plan();
    return typeof value === 'string' ? undefined : value;
  };
  const invalid = () => {
    const value = plan();
    return typeof value === 'string' && username().trim() ? value : undefined;
  };
  return (
    <>
      <SettingsRow
        stackOnNarrow
        label={
          props.catchUp
            ? t('mailImport.catchUpTitle')
            : t('mailImport.sourceProvider')
        }
        description={
          props.catchUp
            ? t('mailImport.catchUpDescription')
            : t('mailImport.sourceDescription')
        }
      >
        <div class="min-w-0 w-full @[460px]:w-64">
          <SettingsSelect
            label={t('mailImport.sourceProvider')}
            options={[
              { id: 'gmail', name: t('mailImport.sourceGmail') },
              { id: 'outlook', name: t('mailImport.sourceOutlook') },
              { id: 'imap', name: t('mailImport.sourceImap') },
            ]}
            value={provider()}
            onChange={(value) => {
              setProvider(value as MailSourceProvider);
              // Gmail labels and server folders are different names.
              setScope('');
            }}
          />
        </div>
      </SettingsRow>
      <div class="ph-no-capture flex flex-wrap gap-3 py-3">
        <Show
          when={provider() === 'imap'}
          fallback={
            <p class="w-full text-xs text-ink-muted">
              {t('mailImport.sourceServer', {
                server:
                  provider() === 'imap'
                    ? ''
                    : `${MAIL_SOURCE_PRESETS[provider() as 'gmail' | 'outlook'].host}:993`,
              })}
            </p>
          }
        >
          <label class="flex min-w-0 flex-[2] basis-48 flex-col gap-1.5">
            <span class="text-xs text-ink-muted">
              {t('mailImport.sourceHost')}
            </span>
            <input
              type="text"
              class="settings-input w-full"
              autocomplete="off"
              placeholder="imap.example.com"
              value={host()}
              onInput={(event) => setHost(event.currentTarget.value)}
            />
          </label>
          <label class="flex min-w-0 flex-1 basis-20 flex-col gap-1.5">
            <span class="text-xs text-ink-muted">
              {t('mailImport.sourcePort')}
            </span>
            <input
              type="number"
              class="settings-input w-full"
              min="1"
              max="65535"
              value={port()}
              onInput={(event) => setPort(event.currentTarget.value)}
            />
          </label>
        </Show>
        <label class="flex min-w-0 flex-[2] basis-48 flex-col gap-1.5">
          <span class="text-xs text-ink-muted">
            {t('mailImport.sourceUsername')}
          </span>
          <input
            type="email"
            class="settings-input w-full"
            autocomplete="off"
            value={username()}
            onInput={(event) => setUsername(event.currentTarget.value)}
          />
        </label>
        <label class="flex w-full min-w-0 flex-col gap-1.5">
          <span class="text-xs text-ink-muted">
            {provider() === 'gmail'
              ? t('mailImport.sourceLabels')
              : t('mailImport.sourceFolders')}
          </span>
          <textarea
            class="settings-input min-h-16 w-full"
            placeholder={t('mailImport.sourceScopeHint')}
            value={scope()}
            onInput={(event) => setScope(event.currentTarget.value)}
          />
        </label>
        <Show when={invalid()}>
          {(value) => (
            <p role="alert" class="w-full text-xs text-failure">
              {invalidText(value())}
            </p>
          )}
        </Show>
      </div>
      <Show when={ready()}>
        {(value) => (
          <div class="flex min-w-0 flex-col gap-2 pb-3 text-xs">
            <p class="text-ink-muted">
              {provider() === 'outlook'
                ? t('mailImport.sourceStepToken')
                : t('mailImport.sourceStepCredentials')}
            </p>
            <pre class="ph-no-capture overflow-x-auto rounded bg-edge-muted/40 p-2 font-mono">
              {value().credentials}
            </pre>
            <p class="text-ink-muted">{t('mailImport.sourceStepSession')}</p>
            <p class="text-ink-muted">{t('mailImport.sourceStepRun')}</p>
            <pre class="ph-no-capture overflow-x-auto rounded bg-edge-muted/40 p-2 font-mono">
              <For each={value().commands}>
                {(line) => (
                  <>
                    {line}
                    {'\n'}
                  </>
                )}
              </For>
            </pre>
            <p class="text-ink-muted">
              {props.catchUp
                ? t('mailImport.catchUpResult')
                : t('mailImport.sourceStepResult')}
            </p>
          </div>
        )}
      </Show>
    </>
  );
}

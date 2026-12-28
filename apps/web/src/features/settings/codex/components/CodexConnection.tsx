import { formatLocale, t } from '@app/lib/i18n';
import OpenAiIcon from '@core/component/AI/assets/openai.svg';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowUpRightIcon from '@icon/system/regular/arrow-up-right.svg';
import { Button, confirmDialog } from '@ui';
import { createSignal, Show } from 'solid-js';
import { MachineSection } from '../../components/connected-runtimes-section';
import { SettingsSelect } from '../../components/settings-select';
import {
  SettingsActionSkeleton,
  SettingsSelectSkeleton,
} from '../../components/settings-skeletons';
import { HarnessIcon } from '../../integration-ui';
import type { CodexConnectionDisplay, CodexLoginDisplay } from '../core/types';

export function CodexConnection(props: {
  connection: CodexConnectionDisplay | undefined;
  login: CodexLoginDisplay | undefined;
  environments: {
    id: string;
    label?: string | null;
    repositories: {
      fullName: string;
      cloneUrl: string;
      defaultBranch: string;
    }[];
  }[];
  environmentsLoading: boolean;
  environmentsError: boolean;
  loading: boolean;
  pending: boolean;
  error: string | undefined;
  onConnect: () => void;
  onCancel: () => void;
  onDisconnect: () => void;
  onRetryEnvironments: () => void;
  onSave: (config: { environmentId: string }) => void;
}) {
  const [environment, setEnvironment] = createSignal<string>();
  const selectedEnvironment = () =>
    environment() ?? props.connection?.environmentId ?? '';
  const hasChanges = () =>
    selectedEnvironment() !== (props.connection?.environmentId ?? '');
  const connected = () => props.connection?.connected === true;
  const loginPending = () => props.login?.status === 'pending';
  const disconnect = async () => {
    if (props.pending) return;
    const confirmed = await confirmDialog({
      title: t('codexConnection.disconnectTitle'),
      body: t('codexConnection.disconnectBody'),
      confirmLabel: t('codexConnection.disconnect'),
      tone: 'danger',
    });
    if (!confirmed || props.pending) return;
    setEnvironment(undefined);
    props.onDisconnect();
  };
  return (
    <MachineSection aria-label={t('codexConnection.label')}>
      <HarnessIcon>
        <OpenAiIcon />
      </HarnessIcon>
      <div class="min-w-0 flex-1">
        <div class="flex min-h-5 items-start justify-between gap-3">
          <h2 class="min-w-0 text-sm/5 font-medium text-ink">Codex</h2>
          <Show when={connected()}>
            <span class="inline-flex h-5 shrink-0 items-center whitespace-nowrap rounded-md bg-success-bg px-2 text-[11px]/none font-medium text-success">
              {t('codexConnection.connected')}
            </span>
          </Show>
        </div>
        <p class="mt-1 text-sm text-ink-muted">{t('codexConnection.intro')}</p>
        <Show when={props.error}>
          <p role="alert" class="mt-3 text-sm text-negative">
            {props.error}
          </p>
        </Show>
        <Show
          when={!props.loading}
          fallback={
            <SettingsActionSkeleton label={t('codexConnection.loading')} />
          }
        >
          <Show
            when={connected()}
            fallback={
              <div class="mt-4 flex flex-col items-start gap-3">
                <Show
                  when={loginPending()}
                  fallback={
                    <>
                      <Show when={props.login?.status === 'expired'}>
                        <p role="status" class="text-sm text-ink-muted">
                          {t('codexConnection.expired')}
                        </p>
                      </Show>
                      <Show when={props.login?.status === 'failed'}>
                        <p role="alert" class="text-sm text-negative">
                          {t('codexConnection.failed')}
                        </p>
                      </Show>
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        class="gap-2"
                        disabled={props.pending}
                        onClick={props.onConnect}
                      >
                        <OpenAiIcon class="size-4" aria-hidden="true" />
                        {t('codexConnection.connect')}
                      </Button>
                      <p class="text-xs text-ink-extra-muted">
                        {t('codexConnection.finishThere')}
                      </p>
                    </>
                  }
                >
                  <p class="text-sm text-ink">
                    {t('codexConnection.enterCode')}
                  </p>
                  <code class="ph-no-capture select-all rounded-md border border-edge-muted bg-input px-4 py-2.5 text-lg font-medium tracking-widest text-ink">
                    {props.login?.userCode}
                  </code>
                  <a
                    class="inline-flex items-center gap-1 text-sm text-ink-muted hover:text-ink"
                    href={props.login?.verificationUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {t('codexConnection.continue')}
                    <ArrowUpRightIcon class="size-3.5" aria-hidden="true" />
                  </a>
                  <p role="status" class="text-xs text-ink-muted">
                    {t('codexConnection.waiting', {
                      time: props.login
                        ? new Date(props.login.expiresAt).toLocaleTimeString(
                            formatLocale(),
                            { hour: 'numeric', minute: '2-digit' }
                          )
                        : '',
                    })}
                  </p>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    disabled={props.pending}
                    onClick={props.onCancel}
                  >
                    {t('codexConnection.cancel')}
                  </Button>
                </Show>
              </div>
            }
          >
            <Show when={props.connection?.email ?? props.connection?.accountId}>
              <p class="mt-1 text-xs text-ink-extra-muted break-all">
                {props.connection?.email ?? props.connection?.accountId}
              </p>
            </Show>
            <div class="mt-4 flex flex-col gap-3">
              <div class="flex w-full max-w-60 flex-col gap-1.5">
                <span class="text-xs font-medium text-ink">
                  {t('codexConnection.environment')}
                </span>
                <SettingsSelect
                  label={t('codexConnection.environment')}
                  placeholder={t('codexConnection.environmentChoose')}
                  options={props.environments.map((item) => ({
                    id: item.id,
                    name: `${item.label ?? item.id}${
                      item.repositories.length
                        ? ` — ${item.repositories.map((repo) => repo.fullName).join(', ')}`
                        : ''
                    }`,
                  }))}
                  value={selectedEnvironment()}
                  disabled={props.environmentsLoading || props.pending}
                  onChange={setEnvironment}
                />
              </div>
              <p class="text-xs text-ink-extra-muted">
                {t('codexConnection.environmentHint')}
              </p>
              <Show when={props.environmentsLoading}>
                <SettingsSelectSkeleton
                  label={t('codexConnection.environmentsLoading')}
                />
              </Show>
              <Show when={props.environmentsError}>
                <div class="flex items-center gap-2">
                  <p role="alert" class="text-sm text-negative">
                    {t('codexConnection.environmentsFailed')}
                  </p>
                  <a
                    href="https://chatgpt.com/codex"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="text-sm text-accent underline"
                  >
                    {t('codexConnection.open')}
                  </a>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={props.onRetryEnvironments}
                  >
                    {t('codexConnection.retry')}
                  </Button>
                </div>
              </Show>
              <Show
                when={
                  !props.environmentsLoading &&
                  !props.environmentsError &&
                  props.environments.length === 0
                }
              >
                <p class="text-xs text-ink-extra-muted">
                  {t('codexConnection.environmentsNone')}
                  <a
                    href="https://chatgpt.com/codex"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="ml-1 text-accent underline"
                  >
                    {t('codexConnection.open')}
                  </a>
                </p>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={props.onRetryEnvironments}
                >
                  {t('codexConnection.retry')}
                </Button>
              </Show>
              <Show when={hasChanges()}>
                <p role="status" class="text-xs text-ink-muted">
                  {t('codexConnection.unsaved')}
                </p>
              </Show>
              <div class="flex gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={
                    props.pending || !hasChanges() || !selectedEnvironment()
                  }
                  onClick={() =>
                    props.onSave({
                      environmentId: selectedEnvironment(),
                    })
                  }
                >
                  {t('codexConnection.save')}
                </Button>
              </div>
            </div>
            <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
              <p class="flex-1 basis-56 text-xs text-ink-extra-muted">
                {t('codexConnection.afterDisconnect')}
              </p>
              <Button
                type="button"
                variant="danger"
                size="sm"
                class="shrink-0"
                aria-label={t('codexConnection.disconnectLabel')}
                disabled={props.pending}
                onClick={() => fireAndForget(disconnect(), 'codex-settings')}
              >
                {t('codexConnection.disconnect')}
              </Button>
            </div>
          </Show>
        </Show>
      </div>
    </MachineSection>
  );
}

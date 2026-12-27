import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  useBeginCodexLogin,
  useCancelCodexLogin,
  useCodexEnvironmentsQuery,
  useCodexLoginQuery,
  useCodexStatusQuery,
  useConfigureCodex,
  useDisconnectCodex,
} from '@queries/auth/codex';
import { createSignal, Show, Suspense } from 'solid-js';
import { SettingsActionSkeleton } from '../../components/settings-skeletons';
import { CodexConnection } from '../components/CodexConnection';

export function CodexHarness() {
  return (
    <Suspense
      fallback={<SettingsActionSkeleton label={t('codexConnection.loading')} />}
    >
      <CodexHarnessContent />
    </Suspense>
  );
}
function CodexHarnessContent() {
  const connection = useCodexStatusQuery();
  const begin = useBeginCodexLogin();
  const cancel = useCancelCodexLogin();
  const disconnect = useDisconnectCodex();
  const configure = useConfigureCodex();
  const [attempt, setAttempt] =
    createSignal<Awaited<ReturnType<typeof begin.mutateAsync>>>();
  const [error, setError] = createSignal<string>();
  const status = useCodexLoginQuery(attempt);
  const connected = () => connection.isSuccess && connection.data.connected;
  const environments = useCodexEnvironmentsQuery(connected);
  const startLogin = async () => {
    setError(undefined);
    try {
      setAttempt(await begin.mutateAsync());
    } catch {
      setError(t('codexConnection.startFailed'));
    }
  };
  const cancelLogin = async () => {
    const current = attempt();
    if (!current) return;
    setError(undefined);
    try {
      await cancel.mutateAsync(current.attemptId);
      setAttempt(undefined);
    } catch {
      setError(t('codexConnection.cancelFailed'));
    }
  };
  const disconnectAccount = async () => {
    setError(undefined);
    try {
      await disconnect.mutateAsync();
      setAttempt(undefined);
    } catch {
      setError(t('codexConnection.disconnectFailed'));
    }
  };
  const save = async (config: { environmentId: string }) => {
    setError(undefined);
    try {
      await configure.mutateAsync(config);
      toast.success(t('codexConnection.saved'));
    } catch {
      setError(t('codexConnection.saveFailed'));
    }
  };
  return (
    <Show
      when={
        connection.isSuccess && connection.data.connected
          ? (connection.data.accountId ?? 'connected')
          : 'disconnected'
      }
      keyed
    >
      {(_account) => (
        <CodexConnection
          connection={
            connection.isSuccess && !connection.isPlaceholderData
              ? connection.data
              : undefined
          }
          loading={connection.isPending || connection.isPlaceholderData}
          login={
            attempt()
              ? {
                  ...attempt()!,
                  status: status.isSuccess ? status.data.status : 'pending',
                }
              : undefined
          }
          environments={environments.isSuccess ? environments.data : []}
          environmentsLoading={environments.isPending}
          environmentsError={environments.isError}
          pending={
            begin.isPending ||
            cancel.isPending ||
            disconnect.isPending ||
            configure.isPending
          }
          error={
            error() ??
            (connection.isError
              ? t('codexConnection.loadFailed')
              : status.isError
                ? t('codexConnection.checkFailed')
                : undefined)
          }
          onConnect={() => fireAndForget(startLogin(), 'codex-settings')}
          onCancel={() => fireAndForget(cancelLogin(), 'codex-settings')}
          onDisconnect={() =>
            fireAndForget(disconnectAccount(), 'codex-settings')
          }
          onRetryEnvironments={() =>
            fireAndForget(environments.refetch(), 'codex-settings')
          }
          onSave={(config) => fireAndForget(save(config), 'codex-settings')}
        />
      )}
    </Show>
  );
}

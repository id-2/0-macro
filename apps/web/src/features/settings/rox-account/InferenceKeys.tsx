import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, For, Match, onCleanup, Show, Switch } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../primitives';
import {
  ScopeOwnershipNotice,
  useAccountScope,
  useScopedDraft,
  useScopedQuery,
} from './AccountScopeContext';
import type {
  InferenceConnectionTestResult,
  InferenceKeyMetadata,
  InferenceKeyStatus,
} from './types';
import { ROX_INFERENCE_BASE_URL } from './types';

function keyStatusLabel(status: InferenceKeyStatus): string {
  switch (status) {
    case 'ready_to_claim':
      return t('roxAccount.inferenceKeysStatusReadyToClaim');
    case 'active':
      return t('roxAccount.inferenceKeysStatusActive');
    case 'revoked':
      return t('roxAccount.inferenceKeysStatusRevoked');
    case 'rotated':
      return t('roxAccount.inferenceKeysStatusRotated');
  }
}

export function InferenceKeys() {
  const scope = useAccountScope();
  const isPersonalScope = () => scope.scopeKind() === 'personal';

  const query = useScopedQuery<InferenceKeyMetadata[]>(
    () => 'inference-keys',
    (ctx) => scope.client().fetchInferenceKeys(ctx),
    { enabled: isPersonalScope }
  );

  const [newKeyName, setNewKeyName] = useScopedDraft(() => '');
  const [exampleTab, setExampleTab] = createSignal<'curl' | 'openai'>('curl');
  const [busy, setBusy] = createSignal(false);
  const [testing, setTesting] = createSignal(false);
  const [copiedUrl, setCopiedUrl] = createSignal(false);

  // Ephemeral one-time claimed secret: lives ONLY in memory, never written to
  // localStorage, sessionStorage, URL, or analytics, and wiped immediately on
  // unmount or account/scope switch.
  const [claimedSecret, setClaimedSecret] = useScopedDraft<{
    keyId: string;
    secret: string;
  } | null>(() => null);

  const [testResult, setTestResult] =
    useScopedDraft<InferenceConnectionTestResult | null>(() => null);

  onCleanup(() => {
    setClaimedSecret(null);
  });

  const handleCreateKey = async () => {
    const label = newKeyName().trim();
    if (!label || busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const created = await scope
        .client()
        .createInferenceKey(req.context, label);
      const current = query.data() ?? [];
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal([created, ...current]);
        setNewKeyName('');
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleClaimKey = async (keyId: string) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const claimed = await scope
        .client()
        .claimInferenceKey(req.context, keyId);
      const current = query.data() ?? [];
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(
          current.map((item) => (item.id === keyId ? claimed.key : item))
        );
        setClaimedSecret({ keyId, secret: claimed.secret });
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRotateKey = async (keyId: string) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      const rotated = await scope
        .client()
        .rotateInferenceKey(req.context, keyId);
      const current = query.data() ?? [];
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal([
          rotated,
          ...current.map((item) =>
            item.id === keyId ? { ...item, status: 'rotated' as const } : item
          ),
        ]);
        setClaimedSecret(null);
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleRevokeKey = async (keyId: string) => {
    if (busy()) return;
    setBusy(true);
    const req = scope.beginScopedRequest();
    try {
      await scope.client().revokeInferenceKey(req.context, keyId);
      const current = query.data() ?? [];
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        query.mutateLocal(
          current.map((item) =>
            item.id === keyId ? { ...item, status: 'revoked' as const } : item
          )
        );
        if (claimedSecret()?.keyId === keyId) {
          setClaimedSecret(null);
        }
      }
    } finally {
      req.finish();
      setBusy(false);
    }
  };

  const handleTestConnection = async (keyId: string) => {
    if (testing()) return;
    setTesting(true);
    const req = scope.beginScopedRequest();
    try {
      const res = await scope
        .client()
        .testInferenceConnection(req.context, keyId);
      if (!req.context.signal.aborted && scope.scopeEpoch() === req.epoch) {
        setTestResult(res);
      }
    } finally {
      req.finish();
      setTesting(false);
    }
  };

  const curlSnippet = () => `curl ${ROX_INFERENCE_BASE_URL}/chat/completions \\
  -H "Authorization: Bearer $ROX_MODEL_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"model":"auto","messages":[{"role":"user","content":"Hello"}]}'`;

  const openaiSnippet = () => `import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "${ROX_INFERENCE_BASE_URL}",
  apiKey: process.env.ROX_MODEL_KEY,
});`;

  return (
    <SettingsPage
      title={t('roxAccount.inferenceKeysTitle')}
      description={t('roxAccount.inferenceKeysDescription')}
      signpost={<ScopeOwnershipNotice />}
    >
      <Show
        when={isPersonalScope()}
        fallback={
          <SettingsCard>
            <div class="p-4 text-sm text-ink-muted">
              {t('roxAccount.teamWorkspacePrivacyGuarantee')}
            </div>
          </SettingsCard>
        }
      >
        <SettingsSection title={t('roxAccount.inferenceKeysEndpointLabel')}>
          <SettingsCard>
            <SettingsRow
              stackOnNarrow
              label={ROX_INFERENCE_BASE_URL}
              description={t('roxAccount.inferenceKeysAuthHeaderNotice')}
            >
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  fireAndForget(
                    Promise.resolve(
                      navigator.clipboard?.writeText(ROX_INFERENCE_BASE_URL)
                    ),
                    'copy-inference-url'
                  );
                  setCopiedUrl(true);
                }}
              >
                {copiedUrl() ? t('roxAccount.copied') : t('roxAccount.copy')}
              </Button>
            </SettingsRow>
          </SettingsCard>
        </SettingsSection>

        <Show when={claimedSecret()}>
          {(secretState) => (
            <SettingsCard>
              <div
                data-claimed-secret-banner
                role="status"
                class="flex flex-col gap-2 bg-alert-bg p-4 text-alert-ink"
              >
                <div class="text-xs font-medium">
                  {t('roxAccount.inferenceKeysClaimedOnceNotice')}
                </div>
                <code class="ph-no-capture break-all rounded bg-panel px-3 py-2 font-mono text-xs text-ink">
                  {secretState().secret}
                </code>
                <div class="flex justify-end">
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => setClaimedSecret(null)}
                  >
                    {t('roxAccount.inferenceKeysHideSecret')}
                  </Button>
                </div>
              </div>
            </SettingsCard>
          )}
        </Show>

        <SettingsSection title={t('roxAccount.inferenceKeysListSection')}>
          <SettingsCard>
            <SettingsRow
              stackOnNarrow
              label={t('roxAccount.inferenceKeysCreateNameLabel')}
            >
              <form
                class="flex items-center gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  fireAndForget(handleCreateKey(), 'rox-create-inference-key');
                }}
              >
                <input
                  type="text"
                  aria-label={t('roxAccount.inferenceKeysCreateNameLabel')}
                  placeholder={t(
                    'roxAccount.inferenceKeysCreateNamePlaceholder'
                  )}
                  class="settings-input w-56 max-w-full"
                  value={newKeyName()}
                  onInput={(event) => setNewKeyName(event.currentTarget.value)}
                />
                <Button
                  type="submit"
                  variant="primary"
                  size="sm"
                  disabled={busy() || !newKeyName().trim()}
                >
                  {t('roxAccount.inferenceKeysCreateButton')}
                </Button>
              </form>
            </SettingsRow>

            <Show when={query.loading()}>
              <div role="status" class="px-4 py-3 text-sm text-ink-muted">
                {t('roxAccount.statusLoading')}
              </div>
            </Show>

            <For each={query.data() ?? []}>
              {(keyItem) => (
                <SettingsRow
                  stackOnNarrow
                  label={
                    <span class="flex flex-wrap items-center gap-2">
                      <span>{keyItem.name}</span>
                      <code class="rounded bg-edge-muted px-1.5 py-0.5 font-mono text-xs text-ink-muted">
                        {keyItem.prefix}…{keyItem.lastFour}
                      </code>
                      <span class="rounded bg-ink/6 px-1.5 py-0.5 text-xs text-ink-muted">
                        {keyStatusLabel(keyItem.status)}
                      </span>
                    </span>
                  }
                  description={`${t('roxAccount.inferenceKeysLimit', {
                    limit: keyItem.limitLabel,
                  })} · ${t('roxAccount.inferenceKeysLastUsed', {
                    date: keyItem.lastUsedAt ?? t('roxAccount.noDataDash'),
                  })}`}
                >
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Show when={keyItem.status === 'ready_to_claim'}>
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(
                            handleClaimKey(keyItem.id),
                            'rox-claim-inference-key'
                          )
                        }
                      >
                        {t('roxAccount.inferenceKeysClaimButton')}
                      </Button>
                    </Show>
                    <Show
                      when={
                        keyItem.status === 'active' ||
                        keyItem.status === 'ready_to_claim'
                      }
                    >
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={testing()}
                        onClick={() =>
                          fireAndForget(
                            handleTestConnection(keyItem.id),
                            'rox-test-inference-key'
                          )
                        }
                      >
                        {t('roxAccount.inferenceKeysTestButton')}
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(
                            handleRotateKey(keyItem.id),
                            'rox-rotate-inference-key'
                          )
                        }
                      >
                        {t('roxAccount.inferenceKeysRotateButton')}
                      </Button>
                      <Button
                        variant="danger"
                        size="sm"
                        disabled={busy()}
                        onClick={() =>
                          fireAndForget(
                            handleRevokeKey(keyItem.id),
                            'rox-revoke-inference-key'
                          )
                        }
                      >
                        {t('roxAccount.inferenceKeysRevokeButton')}
                      </Button>
                    </Show>
                  </div>
                </SettingsRow>
              )}
            </For>
          </SettingsCard>
        </SettingsSection>

        <Show when={testResult()}>
          {(result) => (
            <SettingsSection title={t('roxAccount.inferenceKeysTestSection')}>
              <SettingsCard>
                <div role="status" class="p-4 text-sm">
                  <Switch>
                    <Match
                      when={result().kind === 'paid_access_not_configured'}
                    >
                      <span class="text-alert-ink">
                        {t('roxAccount.inferenceKeysTestPaidNotConfigured')}
                      </span>
                    </Match>
                    <Match when={result().kind === 'ok'}>
                      <span class="text-ink">
                        {t('roxAccount.inferenceKeysTestSuccess', {
                          cost:
                            result().kind === 'ok'
                              ? (
                                  result() as Extract<
                                    InferenceConnectionTestResult,
                                    { kind: 'ok' }
                                  >
                                ).estimatedCost
                              : '',
                        })}
                      </span>
                    </Match>
                    <Match when={result().kind === 'error'}>
                      <span class="text-failure">
                        {t('roxAccount.inferenceKeysTestFailed')}
                      </span>
                    </Match>
                  </Switch>
                </div>
              </SettingsCard>
            </SettingsSection>
          )}
        </Show>

        <SettingsSection title={t('roxAccount.inferenceKeysExamplesSection')}>
          <SettingsCard>
            <div class="flex flex-col gap-3 p-4">
              <div role="tablist" class="flex items-center gap-2">
                <button
                  type="button"
                  role="tab"
                  aria-selected={exampleTab() === 'curl'}
                  class="rounded-md border border-edge-muted px-2.5 py-1 text-xs font-medium text-ink"
                  onClick={() => setExampleTab('curl')}
                >
                  curl
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={exampleTab() === 'openai'}
                  class="rounded-md border border-edge-muted px-2.5 py-1 text-xs font-medium text-ink"
                  onClick={() => setExampleTab('openai')}
                >
                  OpenAI SDK
                </button>
              </div>
              <pre class="overflow-x-auto rounded-lg bg-ink/4 p-3 font-mono text-xs text-ink">
                {exampleTab() === 'curl' ? curlSnippet() : openaiSnippet()}
              </pre>
            </div>
          </SettingsCard>
        </SettingsSection>
      </Show>
    </SettingsPage>
  );
}

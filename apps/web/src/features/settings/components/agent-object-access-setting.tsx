import type { ObjectKind } from '@app/features/agent-requests/core/object-access';
import {
  type AgentReadLevel,
  levelOf,
  type ObjectAccessDenial,
  type ObjectAccessGrant,
  READ_LEVELS,
} from '@app/features/agent-requests/core/object-access-settings';
import {
  agentName,
  useDocumentName,
  useMessageSubject,
} from '@app/features/agent-requests/primitives/object-names';
import {
  objectAccessDefaultsQueryOptions,
  objectAccessDenialsQueryOptions,
  objectAccessGrantsQueryOptions,
  revokeObjectAccessGrant,
  setObjectAccessLevel,
} from '@app/features/agent-requests/queries/object-access-settings';
import { formatLocale, type TranslationKey, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { useCurrentTeamAgents } from '@queries/team-agents/current-team-agents';
import {
  type UseQueryResult,
  useQuery,
  useQueryClient,
} from '@tanstack/solid-query';
import { Button } from '@ui';
import {
  createMemo,
  createSignal,
  For,
  type JSX,
  Show,
  Suspense,
} from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from '../primitives';
import { SettingsSelect } from './settings-select';
import { SettingsRowsSkeleton } from './settings-skeletons';

const KINDS = ['email_message', 'document'] as const;

const KIND_ROW = {
  email_message: 'agentObjectAccess.agentEmail',
  document: 'agentObjectAccess.agentDocuments',
} as const satisfies Record<ObjectKind, TranslationKey>;

const LEVEL = {
  read_content: () => 'agentObjectAccess.readsEverything',
  read_metadata: (kind) =>
    kind === 'document'
      ? 'agentObjectAccess.readsDocumentMetadata'
      : 'agentObjectAccess.readsEmailMetadata',
  discover: () => 'agentObjectAccess.readsExistence',
  hidden: () => 'agentObjectAccess.readsNothing',
} as const satisfies Record<
  AgentReadLevel,
  (kind: ObjectKind) => TranslationKey
>;

const REASON = {
  below_level: 'agentObjectAccess.refusedBelowLevel',
  outside_task: 'agentObjectAccess.refusedOutsideTask',
  external_model: 'agentObjectAccess.refusedExternalModel',
} as const satisfies Record<ObjectAccessDenial['reason'], TranslationKey>;

/**
 * What the viewer's agents may read of their email and documents, what they
 * approved for a task, and what agents were refused.
 */
export function AgentObjectAccessSetting() {
  const account = useQueryAccount();
  const scopeKey = createMemo(() => {
    const viewer = account();
    return viewer && `${viewer.userId}:${viewer.session}`;
  });
  return (
    <Show when={scopeKey()} keyed>
      {(key) => (
        <Suspense fallback={null}>
          <ViewerSetting scopeKey={key} userId={account()?.userId} />
        </Suspense>
      )}
    </Show>
  );
}

function ViewerSetting(props: { scopeKey: string; userId?: string }) {
  const { agents } = useCurrentTeamAgents();
  // The server takes a level only from the person who answers for the agent.
  const own = createMemo(() =>
    agents().filter(
      (agent) => agent.status !== 'released' && agent.createdBy === props.userId
    )
  );
  const grants = useQuery(() => objectAccessGrantsQueryOptions(props.scopeKey));
  const denials = useQuery(() =>
    objectAccessDenialsQueryOptions(props.scopeKey)
  );
  usePending('settings.agents.access_grants', () => grants.isLoading);
  usePending('settings.agents.access_denials', () => denials.isLoading);
  return (
    <>
      <Show when={own().length > 0}>
        <SettingsSection
          title={t('agentObjectAccess.levelsTitle')}
          description={t('agentObjectAccess.levelsDescription')}
        >
          <Levels
            scopeKey={props.scopeKey}
            agentIds={own().map((agent) => agent.userId)}
          />
        </SettingsSection>
      </Show>
      <Show when={grants.isLoadingError || loaded(grants)?.length}>
        <SettingsSection
          title={t('agentObjectAccess.grantsTitle')}
          description={t('agentObjectAccess.grantsDescription')}
        >
          <SettingsCard>
            <Show when={grants.isLoadingError}>
              <Failed>{t('agentObjectAccess.grantsFailed')}</Failed>
            </Show>
            <For each={loaded(grants)}>
              {(grant) => <GrantRow scopeKey={props.scopeKey} grant={grant} />}
            </For>
          </SettingsCard>
        </SettingsSection>
      </Show>
      <Show when={denials.isLoadingError || loaded(denials)?.length}>
        <SettingsSection
          title={t('agentObjectAccess.denialsTitle')}
          description={t('agentObjectAccess.denialsDescription')}
        >
          <SettingsCard>
            <Show when={denials.isLoadingError}>
              <Failed>{t('agentObjectAccess.denialsFailed')}</Failed>
            </Show>
            <For each={loaded(denials)}>
              {(denial) => (
                <ObjectRow
                  scopeKey={props.scopeKey}
                  object={denial}
                  detail={`${t(REASON[denial.reason])} · ${dateTime(denial.decidedAt)}`}
                />
              )}
            </For>
          </SettingsCard>
        </SettingsSection>
      </Show>
    </>
  );
}

/** What was read, kept while a later read fails. */
function loaded<T>(query: UseQueryResult<T>): T | undefined {
  return query.isPending || query.isLoadingError ? undefined : query.data;
}

function Failed(props: { children: JSX.Element }) {
  return <p class="px-4 py-3 text-sm text-negative">{props.children}</p>;
}

function Levels(props: { scopeKey: string; agentIds: string[] }) {
  const defaults = useQuery(() =>
    objectAccessDefaultsQueryOptions(props.scopeKey)
  );
  usePending('settings.agents.access_levels', () => defaults.isLoading);
  return (
    <SettingsCard>
      <Show
        when={loaded(defaults)}
        fallback={
          <Show
            when={defaults.isLoadingError}
            fallback={
              <SettingsRowsSkeleton
                label={t('common.loading')}
                count={props.agentIds.length * KINDS.length}
                control="none"
              />
            }
          >
            <Failed>{t('agentObjectAccess.levelsFailed')}</Failed>
          </Show>
        }
      >
        {(set) => (
          <For each={props.agentIds}>
            {(agentId) => (
              <For each={KINDS}>
                {(kind) => (
                  <LevelRow
                    scopeKey={props.scopeKey}
                    agentId={agentId}
                    kind={kind}
                    level={levelOf(set(), agentId, kind)}
                  />
                )}
              </For>
            )}
          </For>
        )}
      </Show>
    </SettingsCard>
  );
}

function LevelRow(props: {
  scopeKey: string;
  agentId: string;
  kind: ObjectKind;
  level: AgentReadLevel;
}) {
  const queryClient = useQueryClient();
  const [saving, setSaving] = createSignal(false);
  const label = () =>
    t(KIND_ROW[props.kind], { agent: agentName(props.agentId) });
  const save = async (level: AgentReadLevel) => {
    setSaving(true);
    const saved = await setObjectAccessLevel(
      queryClient,
      props.scopeKey,
      props.agentId,
      props.kind,
      level
    );
    setSaving(false);
    if (!saved) toast.failure(t('agentObjectAccess.saveFailed'));
  };
  return (
    <SettingsRow label={label()} stackOnNarrow>
      <SettingsSelect
        class="w-full min-w-0 @[460px]:w-64 @[460px]:shrink-0"
        label={label()}
        options={READ_LEVELS.map((level) => ({
          id: level,
          name: t(LEVEL[level](props.kind)),
        }))}
        value={props.level}
        disabled={saving()}
        onChange={(id) => {
          const level = READ_LEVELS.find((option) => option === id);
          if (level && level !== props.level)
            fireAndForget(save(level), 'agent-object-access-level');
        }}
      />
    </SettingsRow>
  );
}

function GrantRow(props: { scopeKey: string; grant: ObjectAccessGrant }) {
  const queryClient = useQueryClient();
  const [revoking, setRevoking] = createSignal(false);
  const revoke = async () => {
    setRevoking(true);
    const { scopeKey, grant } = props;
    const revoked = await revokeObjectAccessGrant(
      queryClient,
      scopeKey,
      grant.id
    );
    setRevoking(false);
    if (!revoked) toast.failure(t('agentObjectAccess.revokeFailed'));
  };
  const detail = () => {
    const { taskId, expiresAt } = props.grant;
    return (
      <>
        <Show when={taskId}>{(id) => <TaskName id={id()} />}</Show>
        <Show when={taskId && expiresAt}>{' · '}</Show>
        <Show when={expiresAt}>
          {(at) => t('agentObjectAccess.expires', { time: dateTime(at()) })}
        </Show>
      </>
    );
  };
  return (
    <ObjectRow scopeKey={props.scopeKey} object={props.grant} detail={detail()}>
      <Button
        variant="ghost"
        size="sm"
        disabled={revoking()}
        onClick={() => fireAndForget(revoke(), 'agent-object-access-revoke')}
      >
        {t('agentObjectAccess.revoke')}
      </Button>
    </ObjectRow>
  );
}

function TaskName(props: { id: string }) {
  const name = useDocumentName(() => props.id);
  return (
    <>
      {t('agentObjectAccess.forTask', {
        task: name() ?? t('agentObjectAccess.unknownTask'),
      })}
    </>
  );
}

/** An agent and one of the viewer's objects. */
function ObjectRow(props: {
  scopeKey: string;
  object: { agentId: string; objectKind: ObjectKind; objectId: string };
  detail: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <SettingsRow
      label={
        <span class="break-words">
          {agentName(props.object.agentId)}
          {' · '}
          <Show
            when={props.object.objectKind === 'email_message'}
            fallback={<DocumentName id={props.object.objectId} />}
          >
            <MessageSubject
              scopeKey={props.scopeKey}
              id={props.object.objectId}
            />
          </Show>
        </span>
      }
      description={props.detail}
    >
      {props.children}
    </SettingsRow>
  );
}

function DocumentName(props: { id: string }) {
  const name = useDocumentName(() => props.id);
  return <>{name() ?? t('agentObjectAccess.kindDocument')}</>;
}

function MessageSubject(props: { scopeKey: string; id: string }) {
  const subject = useMessageSubject(
    () => props.scopeKey,
    () => props.id
  );
  return <>{subject() ?? t('agentObjectAccess.kindEmailMessage')}</>;
}

function dateTime(value: string): string {
  return new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(value));
}

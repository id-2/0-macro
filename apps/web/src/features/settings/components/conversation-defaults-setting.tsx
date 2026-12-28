import { kindForMode } from '@app/features/agents-view/core/agent-kind';
import {
  type ConversationDefaultProblem,
  defaultModelChoice,
  defaultModelLabel,
  resolveConversationDefault,
  startingAgent,
} from '@app/features/agents-view/core/conversation-defaults';
import type { AgentsMode } from '@app/features/agents-view/core/mode';
import {
  ROX_PERSONA_ID,
  type RosterAgent,
} from '@app/features/agents-view/core/roster';
import { createKeptAgentModels } from '@app/features/agents-view/primitives/kept-agent-model';
import { createPreferredInmemModel } from '@app/features/agents-view/primitives/preferred-inmem-model';
import { createAgentRosterSource } from '@app/features/agents-view/queries/agent-roster-source';
import { createComposerModels } from '@app/features/agents-view/queries/composer-models';
import {
  type ConversationDefaultsSource,
  createConversationDefaults,
} from '@app/features/agents-view/queries/conversation-defaults';
import { AgentModelPicker } from '@app/features/agents-view/views/agent-model-picker';
import { createRecentAgentSelections } from '@app/features/block-agent/context/recent-agent-selections';
import { t } from '@app/lib/i18n';
import { useHasPaidAccess } from '@core/auth/license';
import { PAID_MODELS } from '@core/component/AI/constant';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { Badge, Button } from '@ui';
import { createMemo, Show } from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from '../primitives';

type Hosts = {
  onConnect: (agent: RosterAgent) => void;
  onCreate: () => void;
};

/**
 * Settings › Agents › Defaults: the model or agent new conversations start
 * with, per composer mode. The composer's own selector picks either a model
 * (on Macro, or on the row's agent) or an agent (which fixes the runtime it
 * runs on). A model is saved as its release channel, so the default
 * follows the line's newest release; the picker leads with the channels.
 * Saves on pick; the composer still lets a conversation switch without
 * changing it.
 */
export function ConversationDefaultsSetting(props: Hosts) {
  const roster = createAgentRosterSource();
  const defaults = createConversationDefaults();
  return (
    <Show when={defaults.enabled()}>
      <SettingsSection
        title={t('agentControls.defaultsTitle')}
        target="Defaults"
        description={t('agentControls.defaultsDescription')}
      >
        <SettingsCard class="@container">
          <DefaultRow
            mode="chat"
            roster={roster.roster()}
            settling={roster.loading() || roster.availabilityLoading()}
            defaults={defaults}
            {...props}
          />
          <DefaultRow
            mode="code"
            roster={roster.roster()}
            settling={roster.loading() || roster.availabilityLoading()}
            defaults={defaults}
            {...props}
          />
        </SettingsCard>
      </SettingsSection>
    </Show>
  );
}

function DefaultRow(
  props: Hosts & {
    mode: AgentsMode;
    roster: RosterAgent[];
    settling: boolean;
    defaults: ConversationDefaultsSource;
  }
) {
  const hasPaidAccess = useHasPaidAccess();
  const agents = () =>
    props.roster.filter((agent) => agent.kind === kindForMode(props.mode));
  const saved = () => props.defaults.defaults()[props.mode];
  const savedAgent = () =>
    agents().find((agent) => agent.id === saved()?.agentId);
  const userId = useUserId();
  const recentAgents = createMemo(() => createRecentAgentSelections(userId()));
  const lastRoxModel = createMemo(() => createPreferredInmemModel(userId()));
  const lastAgentModels = createMemo(() => createKeptAgentModels(userId()));
  /** What new conversations start on while nothing is saved. */
  const unsaved = () =>
    saved()
      ? undefined
      : startingAgent({
          agents: agents(),
          settling: props.settling,
          recent: recentAgents().ids(),
        });
  const shown = () => savedAgent() ?? unsaved()?.agent;
  const shownModel = () => {
    if (saved()) return saved()?.model;
    const agent = shown();
    if (!agent) return;
    return agent.id === ROX_PERSONA_ID
      ? lastRoxModel().model()
      : lastAgentModels().model(agent.id);
  };
  const catalog = createComposerModels(shown);
  const resolved = () =>
    resolveConversationDefault({
      saved: saved(),
      agents: agents(),
      settling: props.settling,
      catalog: { available: catalog.available(), models: catalog.models() },
      paidModels: PAID_MODELS,
      hasPaidAccess: hasPaidAccess(),
    });

  const problemText = (problem: ConversationDefaultProblem) => {
    if (problem.kind === 'agent-missing')
      return t('agentControls.defaultAgentMissing');
    if (problem.kind === 'agent-unavailable')
      return problem.agent.unavailableReason ?? '';
    const model = defaultModelLabel(problem.model, catalog.models());
    return problem.needsPlan
      ? t('agentControls.defaultModelNeedsPlan', { model })
      : t('agentControls.defaultModelRetired', { model });
  };

  const save = async (agent: RosterAgent | undefined, model?: string) => {
    try {
      // Picking only an agent saves its own default, which then follows it.
      // A model is saved as its channel, so the default follows the
      // channel's newest release.
      const known = agent?.id === shown()?.id ? catalog.models() : [];
      const value = agent
        ? {
            agentId: agent.id,
            model: model ? defaultModelChoice(model, known) : undefined,
          }
        : undefined;
      if (!(await props.defaults.save(props.mode, value))) return;
      toast.success(t('agentControls.defaultUpdated'));
    } catch {
      toast.failure(t('agentControls.defaultUpdateFailed'));
    }
  };

  const label = () =>
    props.mode === 'code'
      ? t('agentControls.defaultsCode')
      : t('agentControls.defaultsChat');
  const description = () => {
    const problem = resolved()?.problem;
    if (problem)
      return <span class="text-negative">{problemText(problem)}</span>;
    if (saved()) {
      const agent = savedAgent();
      return agent
        ? `${t('agentControls.defaultsSet')} ${t('agentControls.defaultsRunsOn', { runtime: agent.runtime.label })}`
        : undefined;
    }
    const start = unsaved();
    if (!start || props.settling) return t('agentControls.defaultsNotSet');
    const model = shownModel();
    const name = model
      ? `${start.agent.name} · ${defaultModelLabel(model, catalog.models())}`
      : start.agent.name;
    return start.reason === 'recent' || model
      ? t('agentControls.defaultsNotSetRecent', { name })
      : t('agentControls.defaultsNotSetStandard', { name });
  };

  return (
    <SettingsRow
      label={
        <span class="flex flex-wrap items-center gap-2">
          {label()}
          <Badge variant={saved() ? 'secondary' : 'outline'} size="xs">
            {saved()
              ? t('agentControls.defaultsStateSet')
              : t('agentControls.defaultsStateNotSet')}
          </Badge>
        </span>
      }
      description={description()}
      stackOnNarrow
    >
      <div
        role="group"
        aria-label={
          props.mode === 'code'
            ? t('agentControls.defaultsPickerCode')
            : t('agentControls.defaultsPickerChat')
        }
        class="flex min-w-0 items-center gap-2 @[460px]:justify-end"
      >
        <Show when={saved()}>
          <Button
            variant="ghost"
            size="sm"
            onClick={() =>
              fireAndForget(save(undefined), 'settings.conversation-defaults')
            }
          >
            {t('agentControls.defaultsReset')}
          </Button>
        </Show>
        <AgentModelPicker
          agents={agents()}
          selected={shown()}
          modelOverride={shownModel()}
          loading={props.settling}
          openOnList
          onSelect={(agent, model) =>
            fireAndForget(save(agent, model), 'settings.conversation-defaults')
          }
          onConnect={props.onConnect}
          onCreate={props.onCreate}
        />
      </div>
    </SettingsRow>
  );
}

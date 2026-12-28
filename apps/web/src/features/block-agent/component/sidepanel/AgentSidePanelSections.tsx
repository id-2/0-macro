/**
 * The agent block's side-panel sections, in the repo's
 * `component/sidepanel/<X>SidePanelSections.tsx` convention (the PR block's
 * `PrSidePanelSections` is the template): a fragment of
 * `<SidePanel.Section>` elements that self-register into the enclosing
 * `<SidePanel.Layout>`.
 *
 * Session details and activity use the live fold; changed files and totals
 * use the shared PR changes controller.
 */

import { DiffCounts } from '@app/components/diff-view';
import { AgentEvidenceSection } from '@app/features/agent-evidence/agent-evidence-section';
import { AgentActivitySourceProvider } from '@app/features/agent-session-activity/context/agent-activity-source';
import { createAgentActivitySource } from '@app/features/agent-session-activity/queries/create-agent-activity-source';
import { AgentActivitySection } from '@app/features/agent-session-activity/views/agent-activity-section';
import { useOptionalChanges } from '@app/features/changes/context/changes-controller';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { ExtensionSidePanelSections } from '@app/lib/extension-host/views/extension-side-panel-sections';
import { t } from '@app/lib/i18n';
import { SidePanel } from '@components/app/side-panel';
import { EntityMetadata } from '@components/app/side-panel/EntityMetadata';
import { ModelIcon } from '@core/component/AI/component/ProviderIcon';
import { References } from '@core/component/References';
import { enableAgentSessionActivity } from '@core/constant/featureFlags';
import { openExternalUrl } from '@core/util/url';
import GitBranch from '@icon/system/regular/git-branch.svg';
import { useAttachmentReferencesQuery } from '@queries/storage/attachment-references';
import { Skeleton } from '@ui/components/Skeleton';
import { createMemo, For, Show, Suspense } from 'solid-js';
import { match } from 'ts-pattern';
import { useAgentSession } from '../../context/AgentSessionContext';
import { shownSessionModel } from '../../state/session-model';
import { sessionStatus } from '../../state/session-status';
import {
  activityCounts,
  lastRunStop,
  latestPlan,
} from '../../state/session-summary';
import { CountSummary, SessionStatusPill, TodoList } from '../../ui';
import { AgentPullRequestChip } from '../AgentPullRequestChip';
import { AgentTaskChip } from '../AgentTaskChip';
import {
  modelDisplayName,
  sessionHarnessTitle,
  sessionRepositoryUrl,
  showsSessionHarness,
} from '../compose-agent-session-options';

const lastRunLabel = (stop: NonNullable<ReturnType<typeof lastRunStop>>) =>
  match(stop.kind)
    .with('failed', () => t('common.agentLastRunFailed'))
    .with('cancelled', () => t('common.agentLastRunCancelled'))
    .with('max_tokens', 'max_turn_requests', () =>
      t('common.agentLastRunLimited')
    )
    .with('refusal', () => t('common.agentLastRunRefused'))
    .with('end_turn', 'other', () => t('common.agentLastRunFinished'))
    .exhaustive();

export function AgentSidePanelSections() {
  const state = useAgentSession();
  const { sessionId, session, bot, metadata, messages } = state;

  const shownModel = () => {
    const model = state.shownModel();
    return model && shownSessionModel(model, session()?.harness);
  };
  const plan = createMemo(() => latestPlan(messages()));
  const lastRun = createMemo(() => lastRunStop(messages()));
  const changes = useOptionalChanges();
  const files = () => changes?.model.files() ?? [];
  const activity = createMemo(() => activityCounts(messages()));
  const totals = () => changes?.changeCounts();
  const sessionActivityFlag = useFeatureFlag(enableAgentSessionActivity);

  return (
    <>
      <SidePanel.Footer>
        <EntityMetadata
          ownerId={session()?.ownerId}
          createdAt={session()?.createdAt}
          updatedAt={session()?.modifiedAt}
        />
      </SidePanel.Footer>
      <Show when={sessionActivityFlag().enabled && sessionId()}>
        {(id) => <SessionActivitySection sessionId={id()} />}
      </Show>
      <SidePanel.Section
        id="session"
        title={t('common.session')}
        defaultOpen
        order={10}
      >
        <SidePanel.Grid>
          <SidePanel.Row label={t('common.status')}>
            <SessionStatusPill status={sessionStatus(metadata())} />
          </SidePanel.Row>
          <Show when={lastRun()}>
            {(stop) => (
              <SidePanel.Row label={t('common.agentLastRun')}>
                <SidePanel.Pill>
                  <span
                    class="truncate"
                    classList={{ 'text-failure': stop().kind === 'failed' }}
                  >
                    {lastRunLabel(stop())}
                  </span>
                </SidePanel.Pill>
              </SidePanel.Row>
            )}
          </Show>
          <Show when={bot()?.name}>
            {(name) => (
              <SidePanel.Row label={t('common.agent')}>
                <SidePanel.Pill>
                  <span class="truncate">{name()}</span>
                </SidePanel.Pill>
              </SidePanel.Row>
            )}
          </Show>
          <Show when={showsSessionHarness(session() ?? {})}>
            <SidePanel.Row label={t('common.runtime')}>
              <SidePanel.Pill>
                <span class="truncate">
                  {sessionHarnessTitle(session() ?? {})}
                </span>
              </SidePanel.Pill>
            </SidePanel.Row>
          </Show>
          <Show when={shownModel()}>
            {(model) => (
              <SidePanel.Row label={t('common.model')}>
                <SidePanel.Pill>
                  <ModelIcon model={model()} class="size-3" />
                  <span class="truncate">
                    {modelDisplayName(
                      model(),
                      metadata()?.supportedModels ?? []
                    )}
                  </span>
                </SidePanel.Pill>
              </SidePanel.Row>
            )}
          </Show>
          <Show when={sessionRepositoryUrl(session())}>
            {(url) => (
              <SidePanel.Row label={t('common.repository')}>
                <button
                  type="button"
                  class={`${SidePanel.pillClass} hover:bg-hover`}
                  onClick={() => openExternalUrl(url())}
                >
                  <GitBranch class="size-3 shrink-0" />
                  <span class="truncate">{repoName(url())}</span>
                </button>
              </SidePanel.Row>
            )}
          </Show>
          <Show when={session()?.taskId}>
            {(taskId) => (
              <SidePanel.Row label={t('common.task')}>
                <AgentTaskChip taskId={taskId()} />
              </SidePanel.Row>
            )}
          </Show>
          <Show when={session()?.pullRequestUrl}>
            {(url) => (
              <SidePanel.Row label={t('common.pullRequest')}>
                <AgentPullRequestChip url={url()} />
              </SidePanel.Row>
            )}
          </Show>
        </SidePanel.Grid>
      </SidePanel.Section>

      <Show when={plan()}>
        {(entries) => (
          <SidePanel.Section
            id="plan"
            title={t('common.plan')}
            defaultOpen
            order={15}
          >
            <TodoList
              todos={entries().map((entry) => ({
                content: entry.content,
                status: entry.status,
              }))}
            />
          </SidePanel.Section>
        )}
      </Show>

      <Show when={sessionId()}>
        {(id) => (
          <AgentEvidenceSection
            sessionId={id()}
            canReview={session()?.canEdit === true}
          />
        )}
      </Show>

      <Show when={files().length > 0}>
        <SidePanel.Section
          id="files"
          title={
            <SidePanel.CountTitle
              label={t('agentSession.changedFiles')}
              count={files().length}
            />
          }
          defaultOpen
          order={20}
          actions={
            <Show when={totals()}>
              {(counts) => <DiffCounts {...counts()} />}
            </Show>
          }
        >
          <div class="flex flex-col gap-1">
            <For each={files()}>
              {(file) => (
                <div class="flex items-center gap-2 text-xs">
                  <span
                    class="min-w-0 flex-1 truncate text-ink"
                    title={file.path}
                  >
                    {file.path}
                  </span>
                  <DiffCounts
                    additions={file.additions}
                    deletions={file.deletions}
                  />
                </div>
              )}
            </For>
          </div>
        </SidePanel.Section>
      </Show>

      <Show when={activity().some((item) => item.count > 0)}>
        <SidePanel.Section id="activity" title={t('activity.title')} order={30}>
          <div class="text-xs text-ink-muted">
            <CountSummary items={activity()} />
          </div>
        </SidePanel.Section>
      </Show>

      <ReferencesSectionConditional sessionId={sessionId()} />
      <Show when={sessionId()}>
        {(id) => (
          <ExtensionSidePanelSections
            object={{
              type: 'agent-session',
              id: id(),
              title: metadata()?.title ?? session()?.name ?? '',
            }}
          />
        )}
      </Show>
    </>
  );
}

function SessionActivitySection(props: { sessionId: string }) {
  const source = createAgentActivitySource(() => props.sessionId);
  return (
    <AgentActivitySourceProvider value={source}>
      <AgentActivitySection />
    </AgentActivitySourceProvider>
  );
}

/**
 * Where this session is referenced: channel messages that mention or attach
 * it, and documents that mention it. Same section the markdown, email, and
 * call blocks show; hidden until at least one reference exists.
 */
function ReferencesSectionConditional(props: { sessionId?: string }) {
  const references = useAttachmentReferencesQuery(
    () => props.sessionId,
    () => 'agent_session'
  );

  // Gate the resource read on status so a pending query never suspends the
  // enclosing block while the section is hidden anyway.
  const count = () => (references.isSuccess ? references.data.length : 0);

  return (
    <Show when={count() > 0 ? props.sessionId : undefined}>
      {(sessionId) => (
        <SidePanel.Section
          id="references"
          title={
            <SidePanel.CountTitle
              label={t('agentSession.references')}
              count={count()}
            />
          }
          order={40}
        >
          <Suspense
            fallback={
              <Skeleton.List
                label={t('agentSession.loadingReferences')}
                count={2}
              />
            }
          >
            <div class="text-xs">
              <References documentId={sessionId()} entityType="agent_session" />
            </div>
          </Suspense>
        </SidePanel.Section>
      )}
    </Show>
  );
}

/** `https://github.com/org/repo.git` → `org/repo` for a compact pill. */
function repoName(url: string): string {
  const path = url
    .replace(/\.git$/, '')
    .split('/')
    .filter(Boolean);
  const repo = path.at(-1);
  const org = path.at(-2);
  return org && repo && !org.includes(':') ? `${org}/${repo}` : (repo ?? url);
}

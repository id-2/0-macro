import { t } from '@app/lib/i18n';
import BookOpen from '@icon/system/regular/book-open.svg';
import PuzzlePiece from '@icon/system/regular/puzzle-piece.svg';
import Stack from '@icon/system/regular/stack.svg';
import type {
  NamedTool,
  ToolName,
} from '@service-cognition/generated/tools/tool';
import type { ApplyOutcome } from '@service-cognition/generated/tools/types';
import { type Component, createSignal, For, type JSX, Show } from 'solid-js';
import { BaseTool } from './BaseTool';
import { Tool } from './Tool';
import { createToolRenderer, type RenderContext } from './ToolRenderer';

/** What a call did, to what, and what came back. */
type Row = {
  label: string;
  subject?: string | null;
  status?: string;
  /** What came back, one line each, behind a toggle. */
  lines?: string[];
};

function ToolRow(props: {
  icon: Component<JSX.SvgSVGAttributes<SVGSVGElement>>;
  renderContext: RenderContext['renderContext'];
  row: Row;
}) {
  const [expanded, setExpanded] = createSignal(false);
  const lines = () => props.row.lines ?? [];
  return (
    <BaseTool
      icon={props.icon}
      renderContext={props.renderContext}
      type="call"
      response={
        expanded() && lines().length > 0 ? (
          <ul class="max-h-96 overflow-y-auto text-xs text-ink-muted">
            <For each={lines()}>
              {(line) => (
                <li class="whitespace-pre-wrap break-words py-0.5">{line}</li>
              )}
            </For>
          </ul>
        ) : undefined
      }
    >
      <div class="flex min-w-0 flex-1 items-center justify-between gap-3">
        <span class="min-w-0 truncate">
          {props.row.label}
          <Show when={props.row.subject}>
            {(subject) => <span class="text-ink"> {subject()}</span>}
          </Show>
        </span>
        <Tool.ResultToggle
          expanded={expanded()}
          onToggle={() => setExpanded((value) => !value)}
          showToggle={lines().length > 0}
          status={props.row.status}
        />
      </div>
    </BaseTool>
  );
}

function row<TName extends ToolName>(
  name: TName,
  icon: Component<JSX.SvgSVGAttributes<SVGSVGElement>>,
  describe: (
    call: NamedTool<TName, 'call'>['data'],
    response: NamedTool<TName, 'response'>['data'] | undefined
  ) => Row
) {
  return createToolRenderer({
    name,
    render: (ctx) => (
      <ToolRow
        icon={icon}
        renderContext={ctx.renderContext}
        row={describe(ctx.tool.data, ctx.response?.data)}
      />
    ),
  });
}

function outcome(applied: ApplyOutcome['application']): string {
  switch (applied) {
    case 'applied':
      return t('aiToolRows.applied');
    case 'restart_pending':
      return t('aiToolRows.restartPending');
    case 'confirmation_required':
      return t('aiToolRows.confirmationRequired');
    case 'cancelled':
      return t('aiToolRows.cancelled');
    case 'refused':
    case 'failed':
    case 'unknown':
      return t('aiToolRows.notApplied');
  }
}

/** Tools that find, read and change the person's extensions. */
export const extensionToolHandlers = {
  SearchExtensions: row('SearchExtensions', PuzzlePiece, (call, found) => ({
    label: t('aiToolRows.searchExtensions'),
    subject: call.query,
    status: found && t('aiToolRows.extensions', { count: found.total }),
    lines: found?.items.map((item) => item.packageId),
  })),
  ReadExtension: row('ReadExtension', PuzzlePiece, (call, read) => ({
    label: t('aiToolRows.readExtension'),
    subject: read?.title ?? call.packageId,
    status: read && t('aiToolRows.read'),
    lines: read && [read.summary],
  })),
  ReadExtensionHealth: row(
    'ReadExtensionHealth',
    PuzzlePiece,
    (call, health) => ({
      label: t('aiToolRows.readExtensionHealth'),
      subject: call.packageId,
      status:
        health && t('aiToolRows.extensions', { count: health.items.length }),
      lines: health?.items.map((item) => `${item.packageId}: ${item.status}`),
    })
  ),
  ReadExtensionSurfaces: row(
    'ReadExtensionSurfaces',
    PuzzlePiece,
    (_, surfaces) => ({
      label: t('aiToolRows.readExtensionSurfaces'),
      status: surfaces && t('aiToolRows.read'),
      lines: surfaces?.enabledPackages,
    })
  ),
  ListProfileExtensions: row(
    'ListProfileExtensions',
    PuzzlePiece,
    (_, installs) => ({
      label: t('aiToolRows.listExtensions'),
      status:
        installs &&
        t('aiToolRows.extensions', { count: installs.items.length }),
      lines: installs?.items.map(
        (item) => `${item.packageId} ${item.activeVersion}`
      ),
    })
  ),
  PlanExtensionChange: row(
    'PlanExtensionChange',
    PuzzlePiece,
    (call, plan) => ({
      label: t('aiToolRows.planExtensionChange'),
      subject: call.changes.map((change) => change.packageId).join(', '),
      status:
        plan &&
        (plan.consent === 'required'
          ? t('aiToolRows.confirmationRequired')
          : t('aiToolRows.planned')),
      lines: plan?.effect.permissionsAdded,
    })
  ),
  ApplyExtensionChange: row(
    'ApplyExtensionChange',
    PuzzlePiece,
    (_, applied) => ({
      label: t('aiToolRows.applyExtensionChange'),
      status: applied && outcome(applied.application),
    })
  ),
  DraftExtension: row('DraftExtension', PuzzlePiece, (_, draft) => ({
    label: t('aiToolRows.draftExtension'),
    subject: draft?.packageId,
    status: draft && t('aiToolRows.created'),
  })),
  RevokeExtensionPermissions: row(
    'RevokeExtensionPermissions',
    PuzzlePiece,
    (call, revoked) => ({
      label: t('aiToolRows.revokeExtensionPermissions'),
      subject: call.packageId,
      status:
        revoked &&
        t('aiToolRows.permissions', { count: revoked.revoked.length }),
      lines: revoked?.revoked,
    })
  ),
  DeleteExtensionData: row(
    'DeleteExtensionData',
    PuzzlePiece,
    (call, deleted) => ({
      label: t('aiToolRows.deleteExtensionData'),
      subject: call.packageId,
      status: deleted && t('aiToolRows.deleted'),
      lines: deleted?.deleted.map((item) => `${item.kind}: ${item.count}`),
    })
  ),
  SetExtensionSafeMode: row(
    'SetExtensionSafeMode',
    PuzzlePiece,
    (call, mode) => ({
      label: call.on ? t('aiToolRows.safeModeOn') : t('aiToolRows.safeModeOff'),
      status:
        mode &&
        (mode.status === 'confirmation_required'
          ? t('aiToolRows.confirmationRequired')
          : t('aiToolRows.applied')),
    })
  ),
};

/** Tools that search, read and file knowledge base records. */
export const knowledgeBaseToolHandlers = {
  kb_search: row('kb_search', Stack, (call, found) => ({
    label: t('aiToolRows.kbSearch'),
    subject: call.query,
    status: found && t('aiToolRows.records', { count: found.total_count }),
    lines: found?.items.map((item) => item.name),
  })),
  kb_get: row('kb_get', Stack, (_, record) => ({
    label: t('aiToolRows.kbGet'),
    subject: record?.name,
    status: record && t('aiToolRows.read'),
    lines: record?.extracted_text ? [record.extracted_text] : undefined,
  })),
  kb_create: row('kb_create', Stack, (call, record) => ({
    label: t('aiToolRows.kbCreate'),
    subject: record?.name ?? call.title,
    status: record && t('aiToolRows.created'),
  })),
  kb_tag: row('kb_tag', Stack, (_, record) => ({
    label: t('aiToolRows.kbTag'),
    status: record && t('aiToolRows.tags', { count: record.tags.length }),
    lines: record?.tags.map((tag) => tag.name),
  })),
  kb_smartgroup_run: row('kb_smartgroup_run', Stack, (_, group) => ({
    label: t('aiToolRows.kbSmartGroup'),
    subject: group?.smart_group.name,
    status: group && t('aiToolRows.records', { count: group.total_count }),
    lines: group?.items.map((item) => item.name),
  })),
};

/** Tools over the skills registry. */
export const skillRegistryToolHandlers = {
  skills_list: row('skills_list', BookOpen, (call, found) => ({
    label: t('aiToolRows.skillsList'),
    subject: call.query,
    status: found && t('aiToolRows.skills', { count: found.items.length }),
    lines: found?.items.map((skill) => skill.title),
  })),
  skills_read: row('skills_read', BookOpen, (call, skill) => ({
    label: t('aiToolRows.skillsRead'),
    subject: skill?.title ?? call.id_or_slug,
    status: skill && t('aiToolRows.read'),
    lines: skill && [skill.markdown_body],
  })),
  skills_load: row('skills_load', BookOpen, (call, session) => ({
    label: t('aiToolRows.skillsLoad'),
    subject: call.slug,
    status:
      session &&
      t('aiToolRows.skills', { count: session.effective_skills.length }),
    lines: session?.effective_skills.map((skill) => skill.title),
  })),
  skills_unload: row('skills_unload', BookOpen, (call, session) => ({
    label: t('aiToolRows.skillsUnload'),
    subject: call.slug,
    status:
      session &&
      t('aiToolRows.skills', { count: session.effective_skills.length }),
    lines: session?.effective_skills.map((skill) => skill.title),
  })),
};

// SolidJS views for `rox.openspec-review` built strictly on `@rox-one/extension-sdk/ui`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  DiffView,
  EmptyStatePanel,
  Panel,
  Select,
  Tabs,
  TextField,
  toast,
  useHostSetting,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createMemo, createResource, createSignal, For, Show } from 'solid-js';
import {
  allowedActionsForStatus,
  buildSpecPatch,
  type CommentSeverity,
  exportOpenspecMarkdown,
  filterOpenspecComments,
  loadOpenspecThread,
  type OpenspecAction,
  type OpenspecComment,
  type OpenspecError,
  type OpenspecStatus,
  SEVERITIES,
  type SeverityFilter,
  type StatusFilter,
  transitionOpenspecComment,
} from './model';

type PanelTab = 'reviews' | 'export';
type DiffStyle = 'unified' | 'split';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function severityBadgeVariant(
  severity: CommentSeverity
): 'outline' | 'accent' | 'secondary' {
  if (severity === 'blocker' || severity === 'major') return 'outline';
  if (severity === 'minor') return 'accent';
  return 'secondary';
}

function severityBadgeClass(severity: CommentSeverity): string | undefined {
  if (severity === 'blocker') {
    return 'border-failure/40 bg-failure-bg text-failure';
  }
  if (severity === 'major') {
    return 'border-warning/40 bg-warning-bg text-warning';
  }
  return undefined;
}

function statusBadgeVariant(
  status: OpenspecStatus
): 'accent' | 'success' | 'outline' | 'secondary' {
  switch (status) {
    case 'open':
      return 'accent';
    case 'applied':
    case 'resolved':
      return 'success';
    case 'dismissed':
      return 'outline';
  }
}

function errorKey(err: unknown): string {
  const code = (err as Partial<OpenspecError>)?.code;
  switch (code) {
    case 'invalid_spec_id':
      return 'error_invalid_spec_id';
    case 'comment_not_found':
      return 'error_comment_not_found';
    case 'revision_conflict':
      return 'error_revision_conflict';
    case 'invalid_transition':
      return 'error_invalid_transition';
    case 'invalid_note':
      return 'error_invalid_note';
    default:
      return 'error_revision_conflict';
  }
}

function actionToastKey(action: OpenspecAction): string {
  switch (action) {
    case 'apply':
      return 'ui_toast_applied';
    case 'dismiss':
      return 'ui_toast_dismissed';
    case 'resolve':
      return 'ui_toast_resolved';
    case 'reopen':
      return 'ui_toast_reopened';
  }
}

export function OpenspecPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const defaultSeverity = useHostSetting<SeverityFilter>(
    props.host,
    'default-severity-filter',
    'all'
  );

  const [manualSpecId, setManualSpecId] = createSignal('');
  const [manualInput, setManualInput] = createSignal('');
  const specId = () => props.target?.id || manualSpecId();

  const [activeTab, setActiveTab] = createSignal<PanelTab>('reviews');
  const [statusFilter, setStatusFilter] = createSignal<StatusFilter>('open');
  const [severityFilter, setSeverityFilter] = createSignal<SeverityFilter>(
    defaultSeverity.value()
  );
  const [diffStyle, setDiffStyle] = createSignal<DiffStyle>('unified');
  const [noteDrafts, setNoteDrafts] = createSignal<Record<string, string>>({});
  const [busyId, setBusyId] = createSignal<string | undefined>(undefined);

  const [thread, { refetch }] = createResource(specId, async (id) => {
    if (!id) return undefined;
    return loadOpenspecThread(props.host, id);
  });

  const severityOptions = (): SelectOption<SeverityFilter>[] => [
    { value: 'all', label: t('ui_severity_all') },
    ...SEVERITIES.map((sev) => ({
      value: sev as SeverityFilter,
      label: t(`ui_severity_${sev}`),
    })),
  ];

  const comments = createMemo(() => thread()?.comments ?? []);
  const openCount = createMemo(
    () => comments().filter((c) => c.status === 'open').length
  );
  const blockerCount = createMemo(
    () =>
      comments().filter((c) => c.status === 'open' && c.severity === 'blocker')
        .length
  );
  const visibleComments = createMemo(() =>
    filterOpenspecComments(comments(), statusFilter(), severityFilter())
  );
  const markdownExport = createMemo(() => {
    const id = specId();
    if (!id) return '';
    return exportOpenspecMarkdown(id, comments(), statusFilter());
  });

  const handleTransition = async (
    comment: OpenspecComment,
    action: OpenspecAction
  ) => {
    setBusyId(comment.id);
    try {
      await transitionOpenspecComment(props.host, {
        specId: comment.specId,
        commentId: comment.id,
        action,
        ifRevision: comment.revision,
        actorId: props.host.context.profileId,
        note: noteDrafts()[comment.id],
      });
      setNoteDrafts((prev) => ({ ...prev, [comment.id]: '' }));
      toast.success(t(actionToastKey(action)));
      await refetch();
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await refetch();
    } finally {
      setBusyId(undefined);
    }
  };

  const handleCopyExport = async () => {
    const text = markdownExport();
    if (!text) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
    }
    toast.success(t('ui_toast_copied'));
  };

  return (
    <Panel class="h-full" data-ext-panel="rox.openspec-review/openspec-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {props.target?.title || specId() || t('panel_openspec_review')}
          </span>
          <CountBadge count={openCount()} variant="accent" />
          <Show when={blockerCount() > 0}>
            <Badge
              variant="outline"
              size="xs"
              class="border-failure/40 bg-failure-bg text-failure"
            >
              {t('ui_blockers_label', { count: blockerCount() })}
            </Badge>
          </Show>
        </div>
      </Panel.Header>

      <Show
        when={specId()}
        fallback={
          <Panel.Body class="p-4">
            <EmptyStatePanel
              centered
              title={t('ui_open_spec_title')}
              description={t('help_overview')}
            >
              <div class="flex w-full max-w-xs items-end gap-2">
                <TextField
                  value={manualInput()}
                  onChange={setManualInput}
                  class="flex-1"
                >
                  <TextField.Label>
                    {t('ui_open_spec_placeholder')}
                  </TextField.Label>
                  <TextField.Input data-testid="openspec-open-input" />
                </TextField>
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  data-testid="openspec-open-btn"
                  onClick={() => {
                    const next = manualInput().trim();
                    if (next) setManualSpecId(next);
                  }}
                >
                  {t('ui_action_open_spec')}
                </Button>
              </div>
            </EmptyStatePanel>
          </Panel.Body>
        }
      >
        <Panel.Toolbar class="flex-wrap justify-between gap-2">
          <Tabs
            aria-label={t('panel_openspec_review')}
            size="sm"
            value={activeTab()}
            options={[
              {
                value: 'reviews',
                label: t('ui_tab_reviews'),
                count: openCount() > 0 ? openCount() : undefined,
              },
              { value: 'export', label: t('ui_tab_export') },
            ]}
            onChange={(next: PanelTab) => setActiveTab(next)}
          />
          <Show when={activeTab() === 'reviews'}>
            <DiffView.StyleToggle
              value={diffStyle()}
              onChange={(next: DiffStyle) => setDiffStyle(next)}
            />
          </Show>
        </Panel.Toolbar>

        <Panel.Body scroll class="flex flex-col gap-3 p-3">
          <Show when={activeTab() === 'reviews'}>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <Tabs
                aria-label={t('ui_status_all')}
                size="sm"
                value={statusFilter()}
                options={[
                  { value: 'open', label: t('ui_status_open') },
                  { value: 'applied', label: t('ui_status_applied') },
                  { value: 'dismissed', label: t('ui_status_dismissed') },
                  { value: 'resolved', label: t('ui_status_resolved') },
                  { value: 'all', label: t('ui_status_all') },
                ]}
                onChange={(next: StatusFilter) => setStatusFilter(next)}
              />
              <div class="w-40">
                <Select<SelectOption<SeverityFilter>>
                  options={severityOptions()}
                  optionValue="value"
                  optionTextValue="label"
                  value={severityOptions().find(
                    (o) => o.value === severityFilter()
                  )}
                  aria-label={t('ui_severity_all')}
                  onChange={(opt: SelectOption<SeverityFilter> | null) => {
                    if (opt) setSeverityFilter(opt.value);
                  }}
                >
                  <Select.Trigger>
                    <Select.Value<SelectOption<SeverityFilter>>>
                      {(state: {
                        selectedOption: () =>
                          | SelectOption<SeverityFilter>
                          | undefined;
                      }) =>
                        state.selectedOption()?.label ?? t('ui_severity_all')
                      }
                    </Select.Value>
                    <Select.Icon />
                  </Select.Trigger>
                  <Select.Content portalScope="local">
                    <Select.Listbox />
                  </Select.Content>
                </Select>
              </div>
            </div>

            <Show
              when={visibleComments().length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  title={t('ui_empty_comments')}
                  description={t('help_overview')}
                />
              }
            >
              <div class="flex flex-col gap-3" data-testid="openspec-list">
                <For each={visibleComments()}>
                  {(item) => {
                    const diff = createMemo(() => buildSpecPatch(item));
                    const isBusy = () => busyId() === item.id;
                    const actions = () => allowedActionsForStatus(item.status);
                    return (
                      <Card
                        variant="filled"
                        data-testid={`openspec-card-${item.id}`}
                        data-severity={item.severity}
                        data-status={item.status}
                      >
                        <Card.Header class="gap-1.5 pb-2">
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <Badge
                                variant={severityBadgeVariant(item.severity)}
                                size="xs"
                                class={severityBadgeClass(item.severity)}
                              >
                                {t(`ui_severity_${item.severity}`)}
                              </Badge>
                              <Badge
                                variant={statusBadgeVariant(item.status)}
                                size="xs"
                              >
                                {t(`ui_status_${item.status}`)}
                              </Badge>
                              <Badge variant="outline" size="xs">
                                {item.section}
                              </Badge>
                              <Badge variant="outline" size="xs">
                                {t('ui_revision_label', {
                                  revision: item.revision,
                                })}
                              </Badge>
                            </div>
                            <span class="text-xs text-ink-subtle">
                              {t('ui_author_label', { author: item.authorId })}
                            </span>
                          </div>
                          <p class="text-sm font-semibold text-ink">
                            {item.summary}
                          </p>
                          <p class="text-xs text-ink-muted">{item.body}</p>
                        </Card.Header>
                        <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                          <DiffView.Root
                            files={[diff().file]}
                            patch={diff().patch}
                            diffStyle={diffStyle()}
                          >
                            <DiffView.Stack contentClass="p-0 pb-0" />
                          </DiffView.Root>
                          <TextField
                            value={noteDrafts()[item.id] ?? ''}
                            onChange={(val: string) =>
                              setNoteDrafts((prev) => ({
                                ...prev,
                                [item.id]: val,
                              }))
                            }
                          >
                            <TextField.Label>
                              {t('ui_note_label')}
                            </TextField.Label>
                            <TextField.Input
                              placeholder={t('ui_note_placeholder')}
                              data-testid={`openspec-note-${item.id}`}
                            />
                          </TextField>
                        </Card.Body>
                        <Card.Footer class="flex-wrap justify-end gap-1.5 py-2">
                          <For each={actions()}>
                            {(action) => (
                              <Button
                                type="button"
                                variant={
                                  action === 'apply'
                                    ? 'primary'
                                    : action === 'dismiss'
                                      ? 'danger-ghost'
                                      : 'secondary'
                                }
                                size="sm"
                                disabled={isBusy()}
                                data-testid={`openspec-action-${action}-${item.id}`}
                                onClick={() =>
                                  void handleTransition(item, action)
                                }
                              >
                                {t(`ui_action_${action}`)}
                              </Button>
                            )}
                          </For>
                        </Card.Footer>
                      </Card>
                    );
                  }}
                </For>
              </div>
            </Show>
          </Show>

          <Show when={activeTab() === 'export'}>
            <Card variant="filled">
              <Card.Header class="flex-row items-center justify-end pb-2">
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  data-testid="openspec-copy-export"
                  onClick={() => void handleCopyExport()}
                >
                  {t('ui_action_copy_export')}
                </Button>
              </Card.Header>
              <Card.Body class="pt-0">
                <pre
                  class="overflow-x-auto whitespace-pre-wrap rounded border border-border p-2 text-xs text-ink"
                  data-testid="openspec-export-preview"
                >
                  {markdownExport()}
                </pre>
              </Card.Body>
            </Card>
          </Show>
        </Panel.Body>
      </Show>
    </Panel>
  );
}

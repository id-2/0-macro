// SolidJS views for `rox.doc-review` built strictly on `@rox-one/extension-sdk/ui`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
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
  addComment,
  type CommentFilter,
  DEFAULT_MAX_IMPORT_BYTES,
  DOC_FORMATS,
  type DocReviewError,
  type DocumentFormat,
  detectDocumentFormat,
  type ExportFormat,
  exportReviewSummary,
  filterComments,
  formatAnchorLabel,
  loadReviewThread,
  parseAnchorInput,
  type ReviewComment,
  replyToComment,
  setCommentStatus,
  validateAndImportBundle,
} from './model';

type PanelTab = 'threads' | 'import' | 'export';

interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

function errorKey(err: unknown): string {
  const code = (err as Partial<DocReviewError>)?.code;
  switch (code) {
    case 'invalid_document_id':
      return 'error_invalid_document_id';
    case 'invalid_comment':
      return 'error_invalid_comment';
    case 'invalid_anchor':
      return 'error_invalid_anchor';
    case 'comment_not_found':
      return 'error_comment_not_found';
    case 'revision_conflict':
      return 'error_revision_conflict';
    case 'bundle_too_large':
      return 'error_bundle_too_large';
    case 'bundle_malformed':
      return 'error_bundle_malformed';
    case 'bundle_unsafe_path':
      return 'error_bundle_unsafe_path';
    default:
      return 'error_bundle_malformed';
  }
}

export function DocReviewAction(props: SlotProps<'pane-header-action'>) {
  const t = useHostTranslate(props.host);
  const target = () => props.props.target;
  const [thread] = createResource(
    () => target()?.id,
    async (id) => {
      if (!id) return undefined;
      try {
        return await loadReviewThread(props.host, id);
      } catch {
        return undefined;
      }
    }
  );
  const openCount = createMemo(
    () => (thread()?.comments ?? []).filter((c) => c.status === 'open').length
  );

  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      data-testid="doc-review-pane-action"
      onClick={() => void props.host.ui.open('doc-review-panel', target())}
    >
      <span class="text-xs">{t('slot_doc_review_action')}</span>
      <Show when={openCount() > 0}>
        <CountBadge count={openCount()} variant="accent" />
      </Show>
    </Button>
  );
}

export function DocReviewPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const defaultExport = useHostSetting<ExportFormat>(
    props.host,
    'default-export-format',
    'markdown'
  );
  const maxImportBytes = useHostSetting<number>(
    props.host,
    'max-import-bytes',
    DEFAULT_MAX_IMPORT_BYTES
  );

  const [manualDocId, setManualDocId] = createSignal('');
  const [manualInput, setManualInput] = createSignal('');
  const docId = () => props.target?.id || manualDocId();

  const [activeTab, setActiveTab] = createSignal<PanelTab>('threads');
  const [statusFilter, setStatusFilter] = createSignal<CommentFilter>('open');
  const [newFormat, setNewFormat] = createSignal<DocumentFormat>('md');
  const [anchorInput, setAnchorInput] = createSignal('');
  const [bodyInput, setBodyInput] = createSignal('');
  const [replyDrafts, setReplyDrafts] = createSignal<Record<string, string>>(
    {}
  );
  const [importDraft, setImportDraft] = createSignal('');
  const [importError, setImportError] = createSignal<string | undefined>(
    undefined
  );
  const [exportFormat, setExportFormat] = createSignal<ExportFormat>(
    defaultExport.value() === 'json' ? 'json' : 'markdown'
  );
  const [busyId, setBusyId] = createSignal<string | undefined>(undefined);

  const [thread, { refetch }] = createResource(docId, async (id) => {
    if (!id) return undefined;
    return loadReviewThread(props.host, id);
  });

  const formatOptions = (): SelectOption<DocumentFormat>[] =>
    DOC_FORMATS.map((fmt) => ({ value: fmt, label: fmt.toUpperCase() }));

  const exportOptions = (): SelectOption<ExportFormat>[] => [
    { value: 'markdown', label: t('setting_export_format_markdown') },
    { value: 'json', label: t('setting_export_format_json') },
  ];

  const comments = createMemo(() => thread()?.comments ?? []);
  const openCount = createMemo(
    () => comments().filter((c) => c.status === 'open').length
  );
  const resolvedCount = createMemo(
    () => comments().filter((c) => c.status === 'resolved').length
  );
  const visibleComments = createMemo(() =>
    filterComments(comments(), statusFilter())
  );
  const activeFormat = createMemo<DocumentFormat>(() => {
    const loaded = thread();
    if (loaded && loaded.comments.length > 0) return loaded.format;
    const id = docId();
    return id ? detectDocumentFormat(id) : newFormat();
  });

  const exportText = createMemo(() => {
    const loaded = thread();
    if (!loaded) return '';
    return exportReviewSummary(loaded, exportFormat(), statusFilter());
  });

  const handleAddComment = async () => {
    const id = docId();
    if (!id) return;
    setBusyId('__add__');
    try {
      const fmt = newFormat();
      const anchor = parseAnchorInput(fmt, anchorInput());
      await addComment(props.host, {
        documentId: id,
        format: fmt,
        anchor,
        authorId: props.host.context.profileId,
        body: bodyInput(),
      });
      setAnchorInput('');
      setBodyInput('');
      toast.success(t('ui_toast_comment_added'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorKey(err)));
    } finally {
      setBusyId(undefined);
    }
  };

  const handleReply = async (comment: ReviewComment) => {
    const draft = replyDrafts()[comment.id] ?? '';
    setBusyId(comment.id);
    try {
      await replyToComment(props.host, {
        documentId: comment.documentId,
        commentId: comment.id,
        authorId: props.host.context.profileId,
        body: draft,
        ifRevision: comment.revision,
      });
      setReplyDrafts((prev) => ({ ...prev, [comment.id]: '' }));
      toast.success(t('ui_toast_reply_added'));
      await refetch();
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await refetch();
    } finally {
      setBusyId(undefined);
    }
  };

  const handleToggleStatus = async (comment: ReviewComment) => {
    const nextStatus = comment.status === 'open' ? 'resolved' : 'open';
    setBusyId(comment.id);
    try {
      await setCommentStatus(props.host, {
        documentId: comment.documentId,
        commentId: comment.id,
        status: nextStatus,
        actorId: props.host.context.profileId,
        ifRevision: comment.revision,
      });
      toast.success(
        t(nextStatus === 'resolved' ? 'ui_toast_resolved' : 'ui_toast_reopened')
      );
      await refetch();
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await refetch();
    } finally {
      setBusyId(undefined);
    }
  };

  const handleImport = async () => {
    const id = docId();
    if (!id) return;
    setImportError(undefined);
    setBusyId('__import__');
    try {
      const limit = Number(maxImportBytes.value()) || DEFAULT_MAX_IMPORT_BYTES;
      const res = await validateAndImportBundle(
        props.host,
        id,
        importDraft(),
        limit
      );
      setImportDraft('');
      toast.success(t('ui_toast_imported', { count: res.imported }));
      setActiveTab('threads');
      await refetch();
    } catch (err) {
      const msg = t(errorKey(err));
      setImportError(msg);
      toast.failure(msg);
    } finally {
      setBusyId(undefined);
    }
  };

  const handleCopyExport = async () => {
    const text = exportText();
    if (!text) return;
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
    }
    toast.success(t('ui_toast_copied'));
  };

  return (
    <Panel class="h-full" data-ext-panel="rox.doc-review/doc-review-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {props.target?.title || docId() || t('panel_doc_review')}
          </span>
          <Show when={docId()}>
            <Badge variant="outline" size="xs">
              {activeFormat().toUpperCase()}
            </Badge>
          </Show>
          <CountBadge count={openCount()} variant="accent" />
        </div>
      </Panel.Header>

      <Show
        when={docId()}
        fallback={
          <Panel.Body class="p-4">
            <EmptyStatePanel
              centered
              title={t('ui_open_doc_title')}
              description={t('help_overview')}
            >
              <div class="flex w-full max-w-xs items-end gap-2">
                <TextField
                  value={manualInput()}
                  onChange={setManualInput}
                  class="flex-1"
                >
                  <TextField.Label>
                    {t('ui_open_doc_placeholder')}
                  </TextField.Label>
                  <TextField.Input data-testid="doc-review-open-input" />
                </TextField>
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  data-testid="doc-review-open-btn"
                  onClick={() => {
                    const next = manualInput().trim();
                    if (!next) return;
                    setNewFormat(detectDocumentFormat(next));
                    setManualDocId(next);
                  }}
                >
                  {t('ui_action_open_doc')}
                </Button>
              </div>
            </EmptyStatePanel>
          </Panel.Body>
        }
      >
        <Panel.Toolbar class="flex-wrap justify-between gap-2">
          <Tabs
            aria-label={t('panel_doc_review')}
            size="sm"
            value={activeTab()}
            options={[
              {
                value: 'threads',
                label: t('ui_tab_threads'),
                count: openCount() > 0 ? openCount() : undefined,
              },
              { value: 'import', label: t('ui_tab_import') },
              { value: 'export', label: t('ui_tab_export') },
            ]}
            onChange={(next: PanelTab) => setActiveTab(next)}
          />
        </Panel.Toolbar>

        <Panel.Body scroll class="flex flex-col gap-3 p-3">
          <Show when={activeTab() === 'threads'}>
            <Tabs
              aria-label={t('ui_filter_all')}
              size="sm"
              value={statusFilter()}
              options={[
                {
                  value: 'open',
                  label: t('ui_filter_open'),
                  count: openCount(),
                },
                {
                  value: 'resolved',
                  label: t('ui_filter_resolved'),
                  count: resolvedCount(),
                },
                {
                  value: 'all',
                  label: t('ui_filter_all'),
                  count: comments().length,
                },
              ]}
              onChange={(next: CommentFilter) => setStatusFilter(next)}
            />

            <Card variant="filled">
              <Card.Body class="flex flex-col gap-2">
                <div class="flex flex-wrap gap-2">
                  <div class="w-28">
                    <Select<SelectOption<DocumentFormat>>
                      options={formatOptions()}
                      optionValue="value"
                      optionTextValue="label"
                      value={formatOptions().find(
                        (o) => o.value === newFormat()
                      )}
                      aria-label={t('ui_format_label')}
                      onChange={(opt: SelectOption<DocumentFormat> | null) => {
                        if (opt) setNewFormat(opt.value);
                      }}
                    >
                      <Select.Trigger>
                        <Select.Value<SelectOption<DocumentFormat>>>
                          {(state: {
                            selectedOption: () =>
                              | SelectOption<DocumentFormat>
                              | undefined;
                          }) =>
                            state.selectedOption()?.label ??
                            newFormat().toUpperCase()
                          }
                        </Select.Value>
                        <Select.Icon />
                      </Select.Trigger>
                      <Select.Content portalScope="local">
                        <Select.Listbox />
                      </Select.Content>
                    </Select>
                  </div>
                  <TextField
                    value={anchorInput()}
                    onChange={setAnchorInput}
                    class="min-w-0 flex-1"
                  >
                    <TextField.Label>
                      {t('ui_anchor_value_label')}
                    </TextField.Label>
                    <TextField.Input
                      placeholder={t('ui_anchor_value_placeholder')}
                      data-testid="doc-review-anchor-input"
                    />
                  </TextField>
                </div>
                <TextField value={bodyInput()} onChange={setBodyInput}>
                  <TextField.Label>
                    {t('ui_comment_body_label')}
                  </TextField.Label>
                  <TextField.TextArea
                    rows={2}
                    placeholder={t('ui_comment_body_placeholder')}
                    data-testid="doc-review-body-input"
                  />
                </TextField>
                <div class="flex justify-end">
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    disabled={busyId() === '__add__'}
                    data-testid="doc-review-add-btn"
                    onClick={() => void handleAddComment()}
                  >
                    {t('ui_action_add_comment')}
                  </Button>
                </div>
              </Card.Body>
            </Card>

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
              <div class="flex flex-col gap-3" data-testid="doc-review-list">
                <For each={visibleComments()}>
                  {(item) => {
                    const isBusy = () => busyId() === item.id;
                    return (
                      <Card
                        variant="filled"
                        data-testid={`doc-review-comment-${item.id}`}
                        data-status={item.status}
                      >
                        <Card.Header class="gap-1.5 pb-2">
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <Badge variant="outline" size="xs">
                                {item.format.toUpperCase()}
                              </Badge>
                              <Badge variant="secondary" size="xs">
                                {formatAnchorLabel(item.anchor)}
                              </Badge>
                              <Badge
                                variant={
                                  item.status === 'open' ? 'accent' : 'success'
                                }
                                size="xs"
                              >
                                {t(`ui_status_${item.status}`)}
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
                        </Card.Header>
                        <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                          <p class="whitespace-pre-wrap text-sm text-ink">
                            {item.body}
                          </p>
                          <Show when={item.replies.length > 0}>
                            <div class="flex flex-col gap-1 border-t border-border pt-2">
                              <For each={item.replies}>
                                {(reply) => (
                                  <div class="text-xs text-ink-muted">
                                    <span class="font-medium text-ink">
                                      {reply.authorId}:
                                    </span>{' '}
                                    {reply.body}
                                  </div>
                                )}
                              </For>
                            </div>
                          </Show>
                          <div class="flex items-end gap-2 pt-1">
                            <TextField
                              value={replyDrafts()[item.id] ?? ''}
                              onChange={(val: string) =>
                                setReplyDrafts((prev) => ({
                                  ...prev,
                                  [item.id]: val,
                                }))
                              }
                              class="flex-1"
                            >
                              <TextField.Label>
                                {t('ui_action_reply')}
                              </TextField.Label>
                              <TextField.Input
                                placeholder={t('ui_reply_placeholder')}
                                data-testid={`doc-review-reply-input-${item.id}`}
                              />
                            </TextField>
                            <Button
                              type="button"
                              variant="secondary"
                              size="sm"
                              disabled={isBusy()}
                              data-testid={`doc-review-reply-btn-${item.id}`}
                              onClick={() => void handleReply(item)}
                            >
                              {t('ui_action_reply')}
                            </Button>
                          </div>
                        </Card.Body>
                        <Card.Footer class="justify-end gap-2 py-2">
                          <Button
                            type="button"
                            variant={
                              item.status === 'open' ? 'primary' : 'secondary'
                            }
                            size="sm"
                            disabled={isBusy()}
                            data-testid={`doc-review-status-btn-${item.id}`}
                            onClick={() => void handleToggleStatus(item)}
                          >
                            {item.status === 'open'
                              ? t('ui_action_resolve')
                              : t('ui_action_reopen')}
                          </Button>
                        </Card.Footer>
                      </Card>
                    );
                  }}
                </For>
              </div>
            </Show>
          </Show>

          <Show when={activeTab() === 'import'}>
            <Card variant="filled">
              <Card.Body class="flex flex-col gap-2">
                <p class="text-xs text-ink-muted">{t('ui_import_help')}</p>
                <TextField value={importDraft()} onChange={setImportDraft}>
                  <TextField.Label>{t('ui_import_label')}</TextField.Label>
                  <TextField.TextArea
                    rows={6}
                    placeholder={t('ui_import_placeholder')}
                    data-testid="doc-review-import-input"
                  />
                </TextField>
                <Show when={importError()}>
                  {(msg) => (
                    <p
                      class="rounded border border-failure/40 bg-failure-bg px-2 py-1 text-xs text-failure"
                      data-testid="doc-review-import-error"
                    >
                      {msg()}
                    </p>
                  )}
                </Show>
                <div class="flex justify-end">
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    disabled={busyId() === '__import__'}
                    data-testid="doc-review-import-btn"
                    onClick={() => void handleImport()}
                  >
                    {t('ui_action_import')}
                  </Button>
                </div>
              </Card.Body>
            </Card>
          </Show>

          <Show when={activeTab() === 'export'}>
            <Card variant="filled">
              <Card.Header class="flex-row items-center justify-between gap-2 pb-2">
                <div class="w-36">
                  <Select<SelectOption<ExportFormat>>
                    options={exportOptions()}
                    optionValue="value"
                    optionTextValue="label"
                    value={exportOptions().find(
                      (o) => o.value === exportFormat()
                    )}
                    aria-label={t('ui_export_format_label')}
                    onChange={(opt: SelectOption<ExportFormat> | null) => {
                      if (opt) setExportFormat(opt.value);
                    }}
                  >
                    <Select.Trigger>
                      <Select.Value<SelectOption<ExportFormat>>>
                        {(state: {
                          selectedOption: () =>
                            | SelectOption<ExportFormat>
                            | undefined;
                        }) => state.selectedOption()?.label ?? exportFormat()}
                      </Select.Value>
                      <Select.Icon />
                    </Select.Trigger>
                    <Select.Content portalScope="local">
                      <Select.Listbox />
                    </Select.Content>
                  </Select>
                </div>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  data-testid="doc-review-copy-export"
                  onClick={() => void handleCopyExport()}
                >
                  {t('ui_action_copy_export')}
                </Button>
              </Card.Header>
              <Card.Body class="pt-0">
                <pre
                  class="overflow-x-auto whitespace-pre-wrap rounded border border-border p-2 text-xs text-ink"
                  data-testid="doc-review-export-preview"
                >
                  {exportText()}
                </pre>
              </Card.Body>
            </Card>
          </Show>
        </Panel.Body>
      </Show>
    </Panel>
  );
}

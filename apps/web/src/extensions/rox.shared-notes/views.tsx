// SolidJS views for `rox.shared-notes` built on `@rox-one/extension-sdk/ui`.

import type { ChatCardProps, ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  DiffView,
  EmptyStatePanel,
  LexicalMarkdown,
  Panel,
  Tabs,
  TextField,
  ToggleSwitch,
  toast,
  useHostSetting,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createResource,
  createSignal,
  For,
  Show,
} from 'solid-js';
import {
  buildProposalDiff,
  createProposal,
  listProposals,
  loadNote,
  type NoteProposal,
  noteToMarkdown,
  type ProposalAction,
  type ProposalStatus,
  resolveProposal,
  type SharedNoteError,
  updateNoteBlock,
} from './model';

export interface NoteCardPayload {
  readonly documentId: string;
  readonly proposal?: NoteProposal;
}

type NotesTab = 'proposals' | 'editor' | 'preview';
type DiffStyle = 'unified' | 'split';

function statusBadgeVariant(
  status: ProposalStatus
): 'accent' | 'success' | 'outline' | 'secondary' {
  switch (status) {
    case 'pending':
      return 'accent';
    case 'accepted':
      return 'success';
    case 'rejected':
      return 'outline';
    case 'undone':
      return 'secondary';
  }
}

function errorKey(err: unknown): string {
  const code = (err as Partial<SharedNoteError>)?.code;
  switch (code) {
    case 'proposal_stale':
      return 'error_proposal_stale';
    case 'proposal_not_pending':
      return 'error_proposal_not_pending';
    case 'version_conflict':
      return 'error_version_conflict';
    case 'nothing_to_undo':
      return 'error_nothing_to_undo';
    case 'undo_conflict':
      return 'error_undo_conflict';
    case 'forbidden':
      return 'error_forbidden';
    case 'proposal_too_large':
      return 'error_proposal_too_large';
    default:
      return 'error_version_conflict';
  }
}

function actionToastKey(action: ProposalAction): string {
  switch (action) {
    case 'accept':
      return 'ui_toast_accepted';
    case 'reject':
      return 'ui_toast_rejected';
    case 'undo':
      return 'ui_toast_undone';
    case 'redo':
      return 'ui_toast_redone';
  }
}

export function ProposalsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [manualDocId, setManualDocId] = createSignal('');
  const [manualInput, setManualInput] = createSignal('');
  const docId = () => props.target?.id || manualDocId();

  const [activeTab, setActiveTab] = createSignal<NotesTab>('proposals');
  const [diffStyle, setDiffStyle] = createSignal<DiffStyle>('unified');
  const [busyProposalId, setBusyProposalId] = createSignal<string | undefined>(
    undefined
  );
  const [blockDrafts, setBlockDrafts] = createSignal<Record<string, string>>(
    {}
  );
  const [summaryDrafts, setSummaryDrafts] = createSignal<
    Record<string, string>
  >({});
  const [savingBlockId, setSavingBlockId] = createSignal<string | undefined>(
    undefined
  );

  const [proposals, { refetch: refetchProposals }] = createResource(
    docId,
    async (id) => (id ? listProposals(props.host, id) : [])
  );
  const [note, { refetch: refetchNote }] = createResource(docId, async (id) =>
    id ? loadNote(props.host, id) : undefined
  );

  createEffect(() => {
    const loaded = note();
    if (!loaded) return;
    setBlockDrafts((prev) => {
      const next: Record<string, string> = { ...prev };
      for (const block of loaded.blocks) {
        if (!(block.id in next)) {
          next[block.id] = block.text;
        }
      }
      return next;
    });
  });

  const pendingCount = createMemo(
    () => (proposals() ?? []).filter((p) => p.status === 'pending').length
  );

  const reloadAll = async () => {
    await Promise.all([refetchNote(), refetchProposals()]);
  };

  const handleResolve = async (item: NoteProposal, action: ProposalAction) => {
    setBusyProposalId(item.id);
    try {
      await resolveProposal(props.host, {
        documentId: item.documentId,
        proposalId: item.id,
        action,
        expectedVersion: item.version,
        actorId: props.host.context.profileId,
        role: 'editor',
      });
      toast.success(t(actionToastKey(action)));
      await reloadAll();
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await reloadAll();
    } finally {
      setBusyProposalId(undefined);
    }
  };

  const handleSaveBlock = async (blockId: string) => {
    const current = note();
    if (!current) return;
    const nextText = blockDrafts()[blockId] ?? '';
    setSavingBlockId(blockId);
    try {
      await updateNoteBlock(
        props.host,
        current.documentId,
        blockId,
        nextText,
        current.revision
      );
      toast.success(t('ui_toast_saved'));
      await reloadAll();
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await reloadAll();
    } finally {
      setSavingBlockId(undefined);
    }
  };

  const handleCreateProposal = async (
    blockId: string,
    baseRevision: number
  ) => {
    const current = note();
    if (!current) return;
    const nextText = blockDrafts()[blockId] ?? '';
    const summary = summaryDrafts()[blockId] ?? '';
    setSavingBlockId(blockId);
    try {
      await createProposal(props.host, {
        documentId: current.documentId,
        proposalId: `prop-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
        blockId,
        authorId: props.host.context.profileId,
        proposedText: nextText,
        summary,
        baseRevision,
        createdAt: new Date().toISOString(),
      });
      setSummaryDrafts((prev) => ({ ...prev, [blockId]: '' }));
      toast.success(t('ui_toast_proposed'));
      await refetchProposals();
      setActiveTab('proposals');
    } catch (err) {
      toast.failure(t(errorKey(err)));
    } finally {
      setSavingBlockId(undefined);
    }
  };

  return (
    <Panel class="h-full" data-ext-panel="rox.shared-notes/proposals-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-semibold text-ink">
            {note()?.title ?? t('panel_proposals')}
          </span>
          <Show when={note()}>
            {(n) => (
              <Badge variant="outline" size="xs">
                {t('ui_note_revision', { revision: n().revision })}
              </Badge>
            )}
          </Show>
          <CountBadge count={pendingCount()} variant="accent" />
        </div>
      </Panel.Header>

      <Show
        when={docId()}
        fallback={
          <Panel.Body class="p-4">
            <EmptyStatePanel
              centered
              title={t('ui_open_note_empty_title')}
              description={t('help_overview')}
            >
              <div class="flex w-full max-w-xs items-end gap-2">
                <TextField
                  value={manualInput()}
                  onChange={setManualInput}
                  class="flex-1"
                >
                  <TextField.Label>
                    {t('ui_open_note_placeholder')}
                  </TextField.Label>
                  <TextField.Input data-testid="shared-notes-doc-input" />
                </TextField>
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  data-testid="shared-notes-open-btn"
                  onClick={() => {
                    const trimmed = manualInput().trim();
                    if (trimmed) setManualDocId(trimmed);
                  }}
                >
                  {t('ui_open_note_button')}
                </Button>
              </div>
            </EmptyStatePanel>
          </Panel.Body>
        }
      >
        <Panel.Toolbar class="flex-wrap justify-between gap-2">
          <Tabs
            aria-label={t('panel_proposals')}
            size="sm"
            value={activeTab()}
            options={[
              {
                value: 'proposals',
                label: t('ui_tab_proposals'),
                count: pendingCount() > 0 ? pendingCount() : undefined,
              },
              { value: 'editor', label: t('ui_tab_editor') },
              { value: 'preview', label: t('ui_tab_preview') },
            ]}
            onChange={(next: NotesTab) => setActiveTab(next)}
          />
          <Show when={activeTab() === 'proposals'}>
            <DiffView.StyleToggle
              value={diffStyle()}
              onChange={(next: DiffStyle) => setDiffStyle(next)}
            />
          </Show>
        </Panel.Toolbar>

        <Panel.Body scroll class="p-3">
          <Show when={activeTab() === 'proposals'}>
            <Show
              when={(proposals() ?? []).length > 0}
              fallback={
                <EmptyStatePanel
                  centered
                  title={t('ui_empty')}
                  description={t('help_overview')}
                />
              }
            >
              <div class="flex flex-col gap-3" data-testid="proposals-list">
                <For each={proposals() ?? []}>
                  {(item) => {
                    const diff = createMemo(() =>
                      buildProposalDiff(
                        item.documentId,
                        item.blockId,
                        item.baseBlockText,
                        item.proposedText
                      )
                    );
                    const isBusy = () => busyProposalId() === item.id;
                    return (
                      <Card
                        variant="filled"
                        data-proposal-id={item.id}
                        data-proposal-status={item.status}
                        data-testid={`proposal-card-${item.id}`}
                      >
                        <Card.Header class="gap-1.5 pb-2">
                          <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="flex min-w-0 items-center gap-1.5">
                              <span class="truncate text-sm font-semibold text-ink">
                                {item.blockId}
                              </span>
                              <Badge
                                variant={statusBadgeVariant(item.status)}
                                size="xs"
                              >
                                {t(`ui_status_${item.status}`)}
                              </Badge>
                              <Badge variant="outline" size="xs">
                                {t('ui_proposal_version', {
                                  version: item.version,
                                })}
                              </Badge>
                            </div>
                            <Show when={item.resolvedBy}>
                              {(actor) => (
                                <span class="text-xs text-ink-subtle">
                                  {t('ui_resolved_by', { actor: actor() })}
                                </span>
                              )}
                            </Show>
                          </div>
                          <Show when={item.summary}>
                            <p class="text-xs text-ink-muted">{item.summary}</p>
                          </Show>
                        </Card.Header>
                        <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                          <DiffView.Root
                            files={[diff().file]}
                            patch={diff().patch}
                            diffStyle={diffStyle()}
                          >
                            <DiffView.Stack contentClass="p-0 pb-0" />
                          </DiffView.Root>
                        </Card.Body>
                        <Card.Footer class="justify-end gap-1.5 py-2">
                          <Show when={item.status === 'pending'}>
                            <Button
                              type="button"
                              variant="danger-ghost"
                              size="sm"
                              disabled={isBusy()}
                              data-action="reject"
                              data-testid={`proposal-reject-${item.id}`}
                              onClick={() => void handleResolve(item, 'reject')}
                            >
                              {t('ui_reject')}
                            </Button>
                            <Button
                              type="button"
                              variant="primary"
                              size="sm"
                              loading={isBusy()}
                              data-action="accept"
                              data-testid={`proposal-accept-${item.id}`}
                              onClick={() => void handleResolve(item, 'accept')}
                            >
                              {t('ui_accept')}
                            </Button>
                          </Show>
                          <Show when={item.status === 'accepted'}>
                            <Button
                              type="button"
                              variant="secondary"
                              size="sm"
                              loading={isBusy()}
                              data-action="undo"
                              data-testid={`proposal-undo-${item.id}`}
                              onClick={() => void handleResolve(item, 'undo')}
                            >
                              {t('ui_undo')}
                            </Button>
                          </Show>
                          <Show when={item.status === 'undone'}>
                            <Button
                              type="button"
                              variant="secondary"
                              size="sm"
                              loading={isBusy()}
                              data-action="redo"
                              data-testid={`proposal-redo-${item.id}`}
                              onClick={() => void handleResolve(item, 'redo')}
                            >
                              {t('ui_redo')}
                            </Button>
                          </Show>
                        </Card.Footer>
                      </Card>
                    );
                  }}
                </For>
              </div>
            </Show>
          </Show>

          <Show when={activeTab() === 'editor'}>
            <Show
              when={note()}
              fallback={
                <EmptyStatePanel
                  centered
                  title={t('ui_empty')}
                  description={t('help_overview')}
                />
              }
            >
              {(n) => (
                <div class="flex flex-col gap-3" data-testid="notes-editor">
                  <For each={n().blocks}>
                    {(block) => (
                      <Card variant="filled" data-block-id={block.id}>
                        <Card.Header class="pb-2">
                          <div class="flex items-center justify-between gap-2">
                            <span class="text-xs font-semibold text-ink">
                              {block.id}
                            </span>
                            <Badge variant="outline" size="xs">
                              {t('ui_block_revision', {
                                revision: block.revision,
                              })}
                            </Badge>
                          </div>
                        </Card.Header>
                        <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                          <TextField
                            value={blockDrafts()[block.id] ?? block.text}
                            onChange={(value: string) =>
                              setBlockDrafts((prev) => ({
                                ...prev,
                                [block.id]: value,
                              }))
                            }
                          >
                            <TextField.Label>{block.id}</TextField.Label>
                            <TextField.TextArea
                              rows={4}
                              data-testid={`note-block-input-${block.id}`}
                            />
                          </TextField>
                          <div class="rounded-lg border border-edge-muted bg-surface p-2">
                            <span class="mb-1 block text-xs font-medium text-ink-subtle">
                              {t('ui_markdown_preview')}
                            </span>
                            <LexicalMarkdown
                              markdown={blockDrafts()[block.id] ?? block.text}
                            />
                          </div>
                          <TextField
                            value={summaryDrafts()[block.id] ?? ''}
                            onChange={(value: string) =>
                              setSummaryDrafts((prev) => ({
                                ...prev,
                                [block.id]: value,
                              }))
                            }
                          >
                            <TextField.Label>
                              {t('ui_proposal_summary_label')}
                            </TextField.Label>
                            <TextField.Input />
                          </TextField>
                        </Card.Body>
                        <Card.Footer class="justify-end gap-1.5 py-2">
                          <Button
                            type="button"
                            variant="secondary"
                            size="sm"
                            loading={savingBlockId() === block.id}
                            data-testid={`note-propose-${block.id}`}
                            onClick={() =>
                              void handleCreateProposal(
                                block.id,
                                block.revision
                              )
                            }
                          >
                            {t('ui_create_proposal')}
                          </Button>
                          <Button
                            type="button"
                            variant="primary"
                            size="sm"
                            loading={savingBlockId() === block.id}
                            data-testid={`note-save-${block.id}`}
                            onClick={() => void handleSaveBlock(block.id)}
                          >
                            {t('ui_save_block')}
                          </Button>
                        </Card.Footer>
                      </Card>
                    )}
                  </For>
                </div>
              )}
            </Show>
          </Show>

          <Show when={activeTab() === 'preview'}>
            <Show
              when={note()}
              fallback={
                <EmptyStatePanel
                  centered
                  title={t('ui_empty')}
                  description={t('help_overview')}
                />
              }
            >
              {(n) => (
                <Card variant="filled" data-testid="notes-markdown-preview">
                  <Card.Body>
                    <LexicalMarkdown markdown={noteToMarkdown(n())} />
                  </Card.Body>
                </Card>
              )}
            </Show>
          </Show>
        </Panel.Body>
      </Show>
    </Panel>
  );
}

export function NoteCard(props: ChatCardProps<NoteCardPayload>) {
  const t = useHostTranslate(props.host);
  const [storedProposal, { refetch }] = createResource(
    () =>
      props.result?.proposal
        ? {
            documentId: props.result.documentId,
            proposalId: props.result.proposal.id,
          }
        : undefined,
    async (ref) => {
      const list = await listProposals(props.host, ref.documentId);
      return list.find((item) => item.id === ref.proposalId);
    }
  );
  const [busy, setBusy] = createSignal(false);

  const proposal = () => storedProposal() ?? props.result?.proposal;

  const handleAction = async (action: ProposalAction) => {
    const current = proposal();
    if (!current) return;
    setBusy(true);
    try {
      const updated = await resolveProposal(props.host, {
        documentId: current.documentId,
        proposalId: current.id,
        action,
        expectedVersion: current.version,
        actorId: props.host.context.profileId,
        role: 'editor',
      });
      toast.success(t(actionToastKey(action)));
      await refetch();
      await props.submit?.({
        proposalId: updated.proposal.id,
        status: updated.proposal.status,
        version: updated.proposal.version,
      });
    } catch (err) {
      toast.failure(t(errorKey(err)));
      await refetch();
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card
      variant="outlined"
      data-ext-card="rox.shared-notes/note-card"
      data-call-id={props.callId}
    >
      <Show
        when={proposal()}
        fallback={
          <Card.Body>
            <p class="text-sm text-ink-muted">{t('ui_empty')}</p>
          </Card.Body>
        }
      >
        {(p) => {
          const diff = createMemo(() =>
            buildProposalDiff(
              p().documentId,
              p().blockId,
              p().baseBlockText,
              p().proposedText
            )
          );
          return (
            <>
              <Card.Header class="pb-2">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <span class="text-sm font-semibold text-ink">
                    {p().blockId}
                  </span>
                  <Badge
                    variant={statusBadgeVariant(p().status)}
                    size="xs"
                    data-status={p().status}
                  >
                    {t(`ui_status_${p().status}`)}
                  </Badge>
                </div>
                <Show when={p().summary}>
                  <p class="text-xs text-ink-muted">{p().summary}</p>
                </Show>
              </Card.Header>
              <Card.Body class="flex flex-col gap-2 pt-0 pb-2">
                <DiffView.Root
                  files={[diff().file]}
                  patch={diff().patch}
                  diffStyle="unified"
                >
                  <DiffView.Stack contentClass="p-0 pb-0" />
                </DiffView.Root>
                <div class="rounded-lg border border-edge-muted bg-surface p-2">
                  <LexicalMarkdown markdown={p().proposedText} />
                </div>
              </Card.Body>
              <Card.Footer class="justify-end gap-1.5 py-2">
                <Show when={p().status === 'pending'}>
                  <Button
                    type="button"
                    variant="danger-ghost"
                    size="sm"
                    disabled={busy()}
                    data-action="reject"
                    onClick={() => void handleAction('reject')}
                  >
                    {t('ui_reject')}
                  </Button>
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    loading={busy()}
                    data-action="accept"
                    onClick={() => void handleAction('accept')}
                  >
                    {t('ui_accept')}
                  </Button>
                </Show>
                <Show when={p().status === 'accepted'}>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    loading={busy()}
                    data-action="undo"
                    onClick={() => void handleAction('undo')}
                  >
                    {t('ui_undo')}
                  </Button>
                </Show>
                <Show when={p().status === 'undone'}>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    loading={busy()}
                    data-action="redo"
                    onClick={() => void handleAction('redo')}
                  >
                    {t('ui_redo')}
                  </Button>
                </Show>
              </Card.Footer>
            </>
          );
        }}
      </Show>
    </Card>
  );
}

export function SettingsPage(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const requireReview = useHostSetting<boolean>(
    props.host,
    'agent-edits-require-review',
    true
  );
  const delayMs = useHostSetting<number>(props.host, 'autosave-delay-ms', 800);
  const maxBytes = useHostSetting<number>(
    props.host,
    'max-proposal-bytes',
    262144
  );
  const [delayDraft, setDelayDraft] = createSignal(String(delayMs.value()));
  const [maxBytesDraft, setMaxBytesDraft] = createSignal(
    String(maxBytes.value())
  );

  const saveNumber = async (
    raw: string,
    min: number,
    max: number,
    setter: (value: number) => Promise<void>
  ) => {
    const parsed = Number.parseInt(raw, 10);
    if (Number.isNaN(parsed)) return;
    await setter(Math.max(min, Math.min(max, parsed)));
    toast.success(t('ui_toast_saved'));
  };

  return (
    <Panel data-ext-settings="rox.shared-notes">
      <Panel.Header>
        <span class="text-sm font-semibold text-ink">
          {t('panel_settings')}
        </span>
      </Panel.Header>
      <Panel.Body class="flex flex-col gap-3 p-4">
        <Card variant="filled">
          <Card.Body class="flex flex-col gap-3">
            <ToggleSwitch
              size="md"
              label={t('setting_agent-edits-require-review_label')}
              checked={requireReview.value()}
              onChange={(checked: boolean) => {
                void requireReview.set(checked);
              }}
            />
            <div class="flex items-end gap-2">
              <TextField
                value={delayDraft()}
                onChange={setDelayDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_autosave-delay-ms_label')}
                </TextField.Label>
                <TextField.Input type="number" min={200} max={5000} />
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumber(delayDraft(), 200, 5000, delayMs.set)
                }
              >
                {t('ui_save_block')}
              </Button>
            </div>
            <div class="flex items-end gap-2">
              <TextField
                value={maxBytesDraft()}
                onChange={setMaxBytesDraft}
                class="flex-1"
              >
                <TextField.Label>
                  {t('setting_max-proposal-bytes_label')}
                </TextField.Label>
                <TextField.Input type="number" min={1024} max={1048576} />
              </TextField>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() =>
                  void saveNumber(maxBytesDraft(), 1024, 1048576, maxBytes.set)
                }
              >
                {t('ui_save_block')}
              </Button>
            </div>
          </Card.Body>
        </Card>
      </Panel.Body>
    </Panel>
  );
}

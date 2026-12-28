import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult } from '@core/util/result';
import { Telemetry } from '@rox-one/observability';
import {
  ActionDialogShell,
  Button,
  ConfirmDialog,
  Dialog,
  type ManagedDialogProps,
  Skeleton,
} from '@ui';
import { createSignal, For, Match, Show, Switch } from 'solid-js';
import { v7 as uuidv7 } from 'uuid';
import { LayoutNameForm } from '../components/layout-name-form';
import { LayoutRow } from '../components/layout-row';
import type { WorkspaceLayoutHost } from '../context/workspace-layout-host';
import {
  isNameTaken,
  stateSavedOver,
  type WorkspaceLayout,
} from '../core/workspace-layout';
import {
  useCreateWorkspaceLayout,
  useDeleteWorkspaceLayout,
  useUpdateWorkspaceLayout,
  useWorkspaceLayoutsQuery,
} from '../queries/workspace-layouts';

const SURFACE = 'workspace-layouts';

export function WorkspaceLayoutsDialog(
  props: ManagedDialogProps & { host: WorkspaceLayoutHost }
) {
  const query = useWorkspaceLayoutsQuery();
  const create = useCreateWorkspaceLayout();
  const update = useUpdateWorkspaceLayout();
  const remove = useDeleteWorkspaceLayout();
  const [renaming, setRenaming] = createSignal<string>();
  const [deleting, setDeleting] = createSignal<WorkspaceLayout>();
  const [opening, setOpening] = createSignal(false);

  // Reading a pending query's data would suspend the whole dialog.
  const layouts = () => (query.isPending ? [] : (query.data ?? []));
  const busy = () =>
    opening() || create.isPending || update.isPending || remove.isPending;
  const showsOneTab = () =>
    !props.host.hasTabs() &&
    layouts().some((layout) => layout.state.tabs.length > 1);

  /** True once `change` is saved; a failure is told and leaves the dialog as is. */
  const saved = async (change: Promise<unknown>, failure: string) => {
    const result = await catchToResult(() => change);
    if (result.isOk()) return true;

    const conflict = result.error.some(({ code }) => code === 'CONFLICT');
    toast.failure(conflict ? t('workspaceLayouts.conflict') : failure);
    return false;
  };

  const save = (name: string) =>
    saved(
      create.mutateAsync({
        id: uuidv7(),
        name,
        state: props.host.capture(),
      }),
      t('workspaceLayouts.saveFailed')
    );

  const saveOver = async (layout: WorkspaceLayout) => {
    const state = stateSavedOver(
      layout.state,
      props.host.capture(),
      props.host.hasTabs()
    );
    const done = await saved(
      update.mutateAsync({ id: layout.id, state }),
      t('workspaceLayouts.saveFailed')
    );
    if (done) {
      toast.success(t('workspaceLayouts.savedOver', { name: layout.name }));
    }
  };

  const rename = async (layout: WorkspaceLayout, name: string) => {
    const done = await saved(
      update.mutateAsync({ id: layout.id, name }),
      t('workspaceLayouts.renameFailed')
    );
    if (done) setRenaming(undefined);
    return done;
  };

  const confirmDelete = async (layout: WorkspaceLayout) => {
    const done = await saved(
      remove.mutateAsync(layout.id),
      t('workspaceLayouts.deleteFailed')
    );
    if (done) setDeleting(undefined);
  };

  const open = async (layout: WorkspaceLayout) => {
    if (busy()) return;
    setOpening(true);
    try {
      const restored = await Telemetry.span(
        'workspace_layout.restore',
        async (span) => {
          span.setAttr('workspace_layout.id', layout.id);
          span.setAttr('workspace_layout.tab_count', layout.state.tabs.length);
          const done = await props.host.restore(layout.state);
          span.setAttr(
            'workspace_layout.outcome',
            done ? 'restored' : 'refused'
          );
          return done;
        }
      );
      if (restored) {
        props.onOpenChange(false);
        return;
      }
      toast.failure(t('workspaceLayouts.openRefused'));
    } finally {
      setOpening(false);
    }
  };

  return (
    <>
      <Dialog
        open={props.open}
        onOpenChange={props.onOpenChange}
        position="center"
        animate
        class="w-full max-w-[min(28rem,calc(100vw-16px))]"
      >
        <ActionDialogShell>
          <ActionDialogShell.Body>
            <ActionDialogShell.Header>
              <ActionDialogShell.Title>
                {t('workspaceLayouts.title')}
              </ActionDialogShell.Title>
              <ActionDialogShell.Description>
                {t('workspaceLayouts.description')}
              </ActionDialogShell.Description>
            </ActionDialogShell.Header>

            <LayoutNameForm
              label={t('workspaceLayouts.newName')}
              submitLabel={t('workspaceLayouts.save')}
              pending={busy()}
              isTaken={(name) => isNameTaken(layouts(), name)}
              onSubmit={save}
            />

            <Switch>
              <Match when={query.isPending}>
                <Skeleton.List
                  label={t('common.loading')}
                  count={2}
                  class="-mx-3"
                />
              </Match>
              <Match when={query.data === undefined}>
                <div class="flex items-center justify-between gap-2">
                  <p role="alert" class="text-sm text-failure-ink">
                    {t('workspaceLayouts.loadFailed')}
                  </p>
                  <Button
                    variant="ghost"
                    onClick={() => fireAndForget(query.refetch(), SURFACE)}
                  >
                    {t('common.tryAgain')}
                  </Button>
                </div>
              </Match>
              <Match when={layouts().length === 0}>
                <p class="text-sm text-ink-muted">
                  {t('workspaceLayouts.empty')}
                </p>
              </Match>
              <Match when={layouts().length > 0}>
                <ul class="-mx-3 flex flex-col">
                  <For each={layouts()}>
                    {(layout) => (
                      <li>
                        <Show
                          when={renaming() === layout.id}
                          fallback={
                            <LayoutRow
                              layout={layout}
                              disabled={busy()}
                              onOpen={() =>
                                fireAndForget(open(layout), SURFACE)
                              }
                              onSaveOver={() =>
                                fireAndForget(saveOver(layout), SURFACE)
                              }
                              onRename={() => setRenaming(layout.id)}
                              onDelete={() => setDeleting(layout)}
                            />
                          }
                        >
                          <div class="px-3 py-2">
                            <LayoutNameForm
                              label={t('workspaceLayouts.rename')}
                              submitLabel={t('common.rename')}
                              name={layout.name}
                              autofocus
                              pending={busy()}
                              isTaken={(name) =>
                                isNameTaken(layouts(), name, layout.id)
                              }
                              onSubmit={(name) => rename(layout, name)}
                              onCancel={() => setRenaming(undefined)}
                            />
                          </div>
                        </Show>
                      </li>
                    )}
                  </For>
                </ul>
              </Match>
            </Switch>

            <Show when={showsOneTab()}>
              <p class="text-xs text-ink-muted">
                {t('workspaceLayouts.oneTabHere')}
              </p>
            </Show>
          </ActionDialogShell.Body>
        </ActionDialogShell>
      </Dialog>

      <Show when={deleting()}>
        {(layout) => (
          <ConfirmDialog
            open
            onOpenChange={(isOpen) => {
              if (!isOpen && !remove.isPending) setDeleting(undefined);
            }}
            title={t('workspaceLayouts.deleteTitle', { name: layout().name })}
            body={t('workspaceLayouts.deleteBody')}
            confirmLabel={t('common.delete')}
            tone="danger"
            pending={remove.isPending}
            onConfirm={() => fireAndForget(confirmDelete(layout()), SURFACE)}
          />
        )}
      </Show>
    </>
  );
}

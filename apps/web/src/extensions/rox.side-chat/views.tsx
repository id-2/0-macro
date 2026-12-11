// SolidJS views for `rox.side-chat` (D03):
// - SidePanePanel: split pane next to main dialog with backlink badge, reply input, and return button
// - SideListPanel: source session side-panel section listing branched side conversations
// - SettingsPage: displays configured visible rows, auto-focus, max links, and permission health

import type { ComponentProps } from '@macro-inc/extension-sdk';
import {
  createResource,
  createSignal,
  For,
  type JSX,
  onCleanup,
  Show,
} from 'solid-js';
import {
  listSideLinks,
  returnToMainDialog,
  type SideLink,
  sendSideReply,
} from './model';
import {
  type ActiveSidePane,
  getActiveSidePane,
  setActiveSidePane,
  subscribeRefresh,
} from './refresh';

export interface SidePanePanelProps extends ComponentProps {
  readonly onReturn?: (sourceId: string) => void;
  readonly onReplied?: (childId: string, text: string) => void;
}

export function SidePanePanel(props: SidePanePanelProps): JSX.Element {
  const [pane, setPane] = createSignal<ActiveSidePane | undefined>(
    getActiveSidePane()
  );
  const [draft, setDraft] = createSignal('');
  const [sentReplies, setSentReplies] = createSignal<readonly string[]>([]);

  onCleanup(
    subscribeRefresh(() => {
      setPane(getActiveSidePane());
    })
  );

  async function submitReply(): Promise<void> {
    const current = pane();
    const text = draft().trim();
    if (!current || text.length === 0) return;
    await sendSideReply(
      props.host,
      current.childId,
      text,
      sentReplies().length + 1
    );
    setSentReplies((prev) => [...prev, text]);
    setDraft('');
    props.onReplied?.(current.childId, text);
  }

  function handleReturn(): void {
    const current = pane();
    returnToMainDialog();
    setPane(undefined);
    if (current) props.onReturn?.(current.sourceId);
  }

  return (
    <div class="flex flex-col gap-3 p-3 text-sm" data-testid="side-chat-pane">
      <Show
        when={pane()}
        fallback={
          <p class="text-xs text-ink-muted">
            {props.host.ui.t('ui_no_active_side')}
          </p>
        }
      >
        {(current) => (
          <>
            <header class="flex items-center justify-between gap-2 border-b border-edge pb-2">
              <div class="flex flex-col">
                <span class="font-medium">{current().title}</span>
                <span
                  class="text-xs text-ink-muted"
                  data-testid="side-chat-backlink"
                >
                  {props.host.ui.t('ui_backlink', {
                    sourceId: current().sourceId,
                    messageId: current().branchMessageId,
                  })}
                </span>
              </div>
              <button
                type="button"
                class="rounded border border-edge px-2 py-1 text-xs"
                onClick={handleReturn}
              >
                {props.host.ui.t('ui_return_main')}
              </button>
            </header>

            <ul class="flex flex-col gap-1" data-testid="side-chat-replies">
              <For each={sentReplies()}>
                {(line) => (
                  <li class="rounded bg-surface p-2 text-xs">{line}</li>
                )}
              </For>
            </ul>

            <div class="flex gap-2">
              <input
                type="text"
                class="flex-1 rounded border border-edge px-2 py-1"
                aria-label={props.host.ui.t('ui_reply_aria')}
                placeholder={props.host.ui.t('ui_reply_placeholder')}
                value={draft()}
                onInput={(e) => setDraft(e.currentTarget.value)}
              />
              <button
                type="button"
                class="rounded bg-accent px-3 py-1 text-accent-contrast"
                onClick={async () => {
                  await submitReply();
                }}
              >
                {props.host.ui.t('ui_send_reply')}
              </button>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

export function SideListPanel(props: ComponentProps): JSX.Element {
  const sourceId = () =>
    props.target?.type === 'agent-session' ? props.target.id : undefined;
  const [links, { refetch }] = createResource(sourceId, (id) =>
    listSideLinks(props.host, id)
  );
  const limit = () => props.host.settings.get<number>('list-visible-rows') ?? 5;

  onCleanup(
    subscribeRefresh(async (id) => {
      if (id === sourceId()) await refetch();
    })
  );

  async function openLink(link: SideLink): Promise<void> {
    setActiveSidePane({
      sourceId: link.sourceId,
      childId: link.childId,
      branchMessageId: link.branchMessageId,
      title: link.title,
    });
    await props.host.ui.open('side-pane');
  }

  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="side-chat-list">
      <Show
        when={(links() ?? []).length > 0}
        fallback={
          <p class="text-xs text-ink-muted">
            {props.host.ui.t('ui_empty_list')}
          </p>
        }
      >
        <ul class="flex flex-col gap-1">
          <For each={(links() ?? []).slice(0, limit())}>
            {(link) => (
              <li class="flex items-center justify-between gap-2 rounded border border-edge px-2 py-1">
                <div class="flex flex-col">
                  <span class="truncate font-medium">{link.title}</span>
                  <span class="text-xs text-ink-muted">
                    {props.host.ui.t('ui_backlink', {
                      sourceId: link.sourceId,
                      messageId: link.branchMessageId,
                    })}
                  </span>
                </div>
                <button
                  type="button"
                  class="text-xs underline"
                  onClick={async () => {
                    await openLink(link);
                  }}
                >
                  {props.host.ui.t('ui_open_side')}
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </div>
  );
}

export function SettingsPage(props: ComponentProps): JSX.Element {
  const rows = () => props.host.settings.get<number>('list-visible-rows') ?? 5;
  const maxLinks = () =>
    props.host.settings.get<number>('max-links-per-source') ?? 50;
  const hasPerms = () =>
    props.host.permissions.has('sessions.read') &&
    props.host.permissions.has('sessions.start');
  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="side-chat-settings">
      <span>
        {props.host.ui.t('setting_list-visible-rows_label')}: {rows()}
      </span>
      <span class="text-xs text-ink-muted">
        {props.host.ui.t('setting_max-links-per-source_label')}: {maxLinks()}
      </span>
      <Show
        when={hasPerms()}
        fallback={
          <span role="alert" class="text-xs">
            {props.host.ui.t('error_permission_denied')}
          </span>
        }
      >
        <span class="text-xs text-ink-muted">
          {props.host.ui.t('ui_diag_ok')}
        </span>
      </Show>
    </div>
  );
}

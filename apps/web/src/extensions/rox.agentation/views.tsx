// SolidJS UI contributions for `rox.agentation`.
import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  Surface,
  Tabs,
  TextField,
  ToggleSwitch,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  type AnnotationStatus,
  appendAnnotationReply,
  countPending,
  createAnnotationRecord,
  filterByStatus,
  loadAnnotations,
  loadWatchMode,
  saveAnnotations,
  saveWatchMode,
  transitionAnnotationStatus,
  type UiAnnotation,
} from './model';

function statusBadgeVariant(
  status: AnnotationStatus
): 'outline' | 'accent' | 'success' | 'secondary' {
  if (status === 'pending') return 'outline';
  if (status === 'acknowledged') return 'accent';
  if (status === 'resolved') return 'success';
  return 'secondary';
}

export function AgentationOverlay(
  props: SlotProps<'app-overlay'>
): JSX.Element {
  const [items, setItems] = createSignal<UiAnnotation[]>([]);
  const [watching, setWatching] = createSignal(false);
  let watchVersion = 0;

  const pendingCount = createMemo(() => countPending(items()));

  createEffect(() => {
    const startWatchVersion = watchVersion;
    Promise.all([loadAnnotations(props.host), loadWatchMode(props.host)])
      .then(([loaded, watch]) => {
        if (!props.host.context.signal.aborted) {
          setItems(loaded);
          if (watchVersion === startWatchVersion) {
            setWatching(watch);
          }
        }
      })
      .catch(() => {});
  });

  const handleWatchToggle = async (next: boolean) => {
    watchVersion += 1;
    setWatching(next);
    await saveWatchMode(props.host, next);
  };

  return (
    <div class="fixed right-4 bottom-4 z-40" data-testid="agentation-overlay">
      <Surface class="flex items-center gap-2.5 rounded-full border border-edge bg-panel px-3 py-1.5 shadow-sm">
        <Badge
          size="xs"
          variant={watching() ? 'accent' : 'secondary'}
          data-testid="agentation-overlay-watch-badge"
        >
          {watching()
            ? props.host.ui.t('ui_watch_active')
            : props.host.ui.t('ui_watch_paused')}
        </Badge>
        <Badge
          size="xs"
          variant={pendingCount() > 0 ? 'outline' : 'success'}
          class={
            pendingCount() > 0
              ? 'border-warning/40 bg-warning-bg text-warning-ink'
              : undefined
          }
          data-testid="agentation-overlay-pending"
        >
          {props.host.ui.t('ui_overlay_pending', { count: pendingCount() })}
        </Badge>
        <ToggleSwitch
          size="sm"
          checked={watching()}
          aria-label={props.host.ui.t('ui_watch_mode_label')}
          onChange={(next: boolean) => {
            void handleWatchToggle(next);
          }}
          data-testid="agentation-overlay-toggle"
        />
        <Button
          size="xs"
          variant="ghost"
          onClick={() => {
            void props.host.ui.open('agentation-panel');
          }}
          data-testid="agentation-overlay-open"
        >
          {props.host.ui.t('ui_overlay_open')}
        </Button>
      </Surface>
    </div>
  );
}

export function AgentationPanel(props: ComponentProps): JSX.Element {
  const [items, setItems] = createSignal<UiAnnotation[]>([]);
  const [watching, setWatching] = createSignal(false);
  const [statusFilter, setStatusFilter] = createSignal<
    AnnotationStatus | 'all'
  >('all');
  const [route, setRoute] = createSignal('/workspace');
  const [selector, setSelector] = createSignal('');
  const [componentPath, setComponentPath] = createSignal('');
  const [comment, setComment] = createSignal('');
  const [replyDrafts, setReplyDrafts] = createSignal<Record<string, string>>(
    {}
  );
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);
  let itemsVersion = 0;
  let watchVersion = 0;

  createEffect(() => {
    const startItemsVersion = itemsVersion;
    const startWatchVersion = watchVersion;
    Promise.all([loadAnnotations(props.host), loadWatchMode(props.host)])
      .then(([loaded, watch]) => {
        if (props.host.context.signal.aborted) return;
        if (itemsVersion === startItemsVersion) setItems(loaded);
        if (watchVersion === startWatchVersion) setWatching(watch);
      })
      .catch(() => {});
  });

  const visibleItems = createMemo(() =>
    filterByStatus(items(), statusFilter())
  );

  const pendingCount = createMemo(() => countPending(items()));

  const handleWatchToggle = async (next: boolean) => {
    watchVersion += 1;
    setWatching(next);
    await saveWatchMode(props.host, next);
  };

  const handleAdd = async () => {
    setErrorKey(undefined);
    const created = createAnnotationRecord({
      route: route(),
      selector: selector(),
      componentPath: componentPath(),
      comment: comment(),
    });
    if (!created.ok) {
      setErrorKey(created.errorKey);
      return;
    }
    itemsVersion += 1;
    const next = [created.item, ...items()];
    setItems(next);
    setSelector('');
    setComponentPath('');
    setComment('');
    await saveAnnotations(props.host, next);
    props.host.ui.toast('ui_notice_added');
  };

  const handleStatusChange = async (
    annotationId: string,
    status: AnnotationStatus
  ) => {
    itemsVersion += 1;
    const next = transitionAnnotationStatus(items(), annotationId, status);
    setItems(next);
    await saveAnnotations(props.host, next);
    props.host.ui.toast('ui_notice_updated');
  };

  const handleReply = async (annotationId: string) => {
    const draft = (replyDrafts()[annotationId] ?? '').trim();
    if (draft.length === 0) {
      setErrorKey('ui_error_empty_reply');
      return;
    }
    setErrorKey(undefined);
    itemsVersion += 1;
    const next = appendAnnotationReply(items(), annotationId, draft, 'agent');
    setItems(next);
    setReplyDrafts((prev) => ({ ...prev, [annotationId]: '' }));
    await saveAnnotations(props.host, next);
    props.host.ui.toast('ui_notice_replied');
  };

  return (
    <Panel class="min-h-0 flex-1" data-testid="agentation-panel">
      <Panel.Header class="justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="truncate text-sm font-medium text-ink">
            {props.host.ui.t('panel_title')}
          </span>
          <Badge
            size="xs"
            variant={pendingCount() > 0 ? 'outline' : 'success'}
            class={
              pendingCount() > 0
                ? 'border-warning/40 bg-warning-bg text-warning-ink'
                : undefined
            }
          >
            {props.host.ui.t('ui_overlay_pending', { count: pendingCount() })}
          </Badge>
        </div>
        <ToggleSwitch
          size="sm"
          checked={watching()}
          label={props.host.ui.t('ui_watch_mode_label')}
          aria-label={props.host.ui.t('ui_watch_mode_label')}
          onChange={(next: boolean) => {
            void handleWatchToggle(next);
          }}
          data-testid="agentation-watch-toggle"
        />
      </Panel.Header>

      <Panel.Toolbar class="flex flex-col items-stretch gap-2">
        <Tabs
          aria-label={props.host.ui.t('ui_filter_status_label')}
          size="sm"
          value={statusFilter()}
          options={[
            { value: 'all', label: props.host.ui.t('ui_status_all') },
            { value: 'pending', label: props.host.ui.t('status_pending') },
            {
              value: 'acknowledged',
              label: props.host.ui.t('status_acknowledged'),
            },
            { value: 'resolved', label: props.host.ui.t('status_resolved') },
            { value: 'dismissed', label: props.host.ui.t('status_dismissed') },
          ]}
          onChange={(next: AnnotationStatus | 'all') => setStatusFilter(next)}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Card variant="outlined" data-testid="agentation-create-card">
          <Card.Body class="flex flex-col gap-2">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('ui_add_heading')}
            </span>
            <Show when={errorKey()}>
              {(key) => (
                <p
                  role="alert"
                  class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
                  data-testid="agentation-error"
                >
                  {props.host.ui.t(key())}
                </p>
              )}
            </Show>
            <Input
              size="sm"
              value={route()}
              placeholder="/workspace"
              aria-label={props.host.ui.t('ui_field_route')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setRoute(event.currentTarget.value)}
              data-testid="agentation-input-route"
            />
            <Input
              size="sm"
              value={selector()}
              placeholder="[data-slot='toolbar']"
              aria-label={props.host.ui.t('ui_field_selector')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setSelector(event.currentTarget.value)}
              data-testid="agentation-input-selector"
            />
            <Input
              size="sm"
              value={componentPath()}
              placeholder="apps/web/src/components/Toolbar.tsx"
              aria-label={props.host.ui.t('ui_field_component')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setComponentPath(event.currentTarget.value)}
              data-testid="agentation-input-component"
            />
            <TextField
              value={comment()}
              onChange={(value: string) => setComment(value)}
            >
              <TextField.Label>
                {props.host.ui.t('ui_field_comment')}
              </TextField.Label>
              <TextField.TextArea
                rows={2}
                aria-label={props.host.ui.t('ui_field_comment')}
                data-testid="agentation-input-comment"
              />
            </TextField>
            <div class="flex justify-end">
              <Button
                size="sm"
                variant="primary"
                onClick={() => {
                  void handleAdd();
                }}
                data-testid="agentation-btn-add"
              >
                {props.host.ui.t('ui_action_add')}
              </Button>
            </div>
          </Card.Body>
        </Card>

        <Show
          when={visibleItems().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={props.host.ui.t('ui_empty_title')}
              description={props.host.ui.t('ui_empty_description')}
              class="py-6"
            />
          }
        >
          <div class="flex flex-col gap-2.5" data-testid="agentation-list">
            <For each={visibleItems()}>
              {(item) => (
                <Card
                  variant="filled"
                  class="border border-edge"
                  data-testid={`agentation-item-${item.id}`}
                >
                  <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted">
                    <span class="truncate text-xs font-medium text-ink">
                      {item.route}
                    </span>
                    <Badge
                      size="xs"
                      variant={statusBadgeVariant(item.status)}
                      class={
                        item.status === 'pending'
                          ? 'border-warning/40 bg-warning-bg text-warning-ink'
                          : undefined
                      }
                      data-testid={`agentation-status-${item.id}`}
                    >
                      {props.host.ui.t(`status_${item.status}`)}
                    </Badge>
                  </Card.Header>
                  <Card.Body class="flex flex-col gap-2 text-xs">
                    <p class="text-ink">{item.comment}</p>
                    <div class="flex flex-col gap-0.5 text-ink-muted">
                      <span class="truncate">{item.selector}</span>
                      <span class="truncate">{item.componentPath}</span>
                    </div>
                    <Show when={item.replies.length > 0}>
                      <div class="flex flex-col gap-1 border-t border-edge-muted pt-2">
                        <span class="font-medium text-ink-muted">
                          {props.host.ui.t('ui_replies_heading', {
                            count: item.replies.length,
                          })}
                        </span>
                        <For each={item.replies}>
                          {(reply) => (
                            <Surface class="rounded-md border border-edge-muted bg-panel px-2 py-1">
                              <span class="font-medium text-ink">
                                {props.host.ui.t(`ui_author_${reply.author}`)}:{' '}
                              </span>
                              <span class="text-ink-muted">{reply.body}</span>
                            </Surface>
                          )}
                        </For>
                      </div>
                    </Show>
                    <div class="flex items-center gap-2 pt-1">
                      <Input
                        size="sm"
                        value={replyDrafts()[item.id] ?? ''}
                        placeholder={props.host.ui.t('ui_reply_placeholder')}
                        aria-label={props.host.ui.t('ui_reply_placeholder')}
                        onInput={(
                          event: InputEvent & {
                            currentTarget: HTMLInputElement;
                          }
                        ) => {
                          const value = event.currentTarget.value;
                          setReplyDrafts((prev) => ({
                            ...prev,
                            [item.id]: value,
                          }));
                        }}
                        data-testid={`agentation-reply-input-${item.id}`}
                      />
                      <Button
                        size="xs"
                        variant="secondary"
                        onClick={() => {
                          void handleReply(item.id);
                        }}
                        data-testid={`agentation-reply-btn-${item.id}`}
                      >
                        {props.host.ui.t('ui_action_reply')}
                      </Button>
                    </div>
                  </Card.Body>
                  <Card.Footer class="flex flex-wrap items-center justify-end gap-1.5">
                    <Button
                      size="xs"
                      variant="outline"
                      disabled={item.status === 'acknowledged'}
                      onClick={() => {
                        void handleStatusChange(item.id, 'acknowledged');
                      }}
                      data-testid={`agentation-ack-${item.id}`}
                    >
                      {props.host.ui.t('ui_action_acknowledge')}
                    </Button>
                    <Button
                      size="xs"
                      variant="primary"
                      disabled={item.status === 'resolved'}
                      onClick={() => {
                        void handleStatusChange(item.id, 'resolved');
                      }}
                      data-testid={`agentation-resolve-${item.id}`}
                    >
                      {props.host.ui.t('ui_action_resolve')}
                    </Button>
                    <Button
                      size="xs"
                      variant="ghost"
                      disabled={item.status === 'dismissed'}
                      onClick={() => {
                        void handleStatusChange(item.id, 'dismissed');
                      }}
                      data-testid={`agentation-dismiss-${item.id}`}
                    >
                      {props.host.ui.t('ui_action_dismiss')}
                    </Button>
                  </Card.Footer>
                </Card>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

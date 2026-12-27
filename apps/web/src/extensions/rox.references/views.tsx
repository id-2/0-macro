// SolidJS UI contributions for `rox.references`.
import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  Dialog,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  Surface,
  Tabs,
  TextField,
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
  collectReferenceTags,
  createReferenceRecord,
  filterReferences,
  isAllowedReferenceUrl,
  loadReferences,
  type ReferenceItem,
  saveReferences,
} from './model';

export function ReferencesPanel(props: ComponentProps): JSX.Element {
  const [items, setItems] = createSignal<ReferenceItem[]>([]);
  const [scope, setScope] = createSignal<'all' | 'pinned'>('all');
  const [tagFilter, setTagFilter] = createSignal<string | 'all'>('all');
  const [title, setTitle] = createSignal('');
  const [imageUrl, setImageUrl] = createSignal('');
  const [note, setNote] = createSignal('');
  const [tagsInput, setTagsInput] = createSignal('');
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);
  const [lightboxId, setLightboxId] = createSignal<string | undefined>(
    undefined
  );

  const pinnedFirst = () => Boolean(props.host.settings.get('pinned-first'));
  let itemsVersion = 0;

  createEffect(() => {
    const startItemsVersion = itemsVersion;
    loadReferences(props.host)
      .then((loaded) => {
        if (
          !props.host.context.signal.aborted &&
          itemsVersion === startItemsVersion
        ) {
          setItems(loaded);
        }
      })
      .catch(() => {});
  });

  const tagOptions = createMemo(() => [
    { value: 'all', label: props.host.ui.t('ui_tag_all') },
    ...collectReferenceTags(items()).map((tag) => ({ value: tag, label: tag })),
  ]);

  const visibleItems = createMemo(() =>
    filterReferences(items(), {
      scope: scope(),
      tag: tagFilter(),
      pinnedFirst: pinnedFirst(),
      targetId: props.target?.id,
    })
  );

  const lightboxItem = createMemo(() => {
    const id = lightboxId();
    if (!id) return undefined;
    return items().find((item) => item.id === id);
  });

  const handleAdd = async () => {
    setErrorKey(undefined);
    const created = createReferenceRecord({
      title: title(),
      imageUrl: imageUrl(),
      note: note(),
      tags: tagsInput(),
      targetId: props.target?.id,
    });
    if (!created.ok) {
      setErrorKey(created.errorKey);
      return;
    }
    itemsVersion += 1;
    const next = [created.item, ...items()];
    setItems(next);
    setTitle('');
    setImageUrl('');
    setNote('');
    setTagsInput('');
    await saveReferences(props.host, next);
    props.host.ui.toast('ui_notice_added');
  };

  const handleTogglePin = async (referenceId: string) => {
    itemsVersion += 1;
    const next = items().map((item) =>
      item.id === referenceId ? { ...item, pinned: !item.pinned } : item
    );
    setItems(next);
    await saveReferences(props.host, next);
    props.host.ui.toast('ui_notice_pinned');
  };

  return (
    <Panel class="min-h-0 flex-1" data-testid="references-panel">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('panel_title')}
        </span>
        <Badge size="xs" variant="secondary">
          {items().length}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar class="flex flex-wrap items-center gap-2">
        <Tabs
          aria-label={props.host.ui.t('panel_title')}
          size="sm"
          value={scope()}
          options={[
            { value: 'all', label: props.host.ui.t('ui_tab_all') },
            { value: 'pinned', label: props.host.ui.t('ui_tab_pinned') },
          ]}
          onChange={(next: 'all' | 'pinned') => setScope(next)}
        />
        <div class="min-w-32 flex-1">
          <Select
            aria-label={props.host.ui.t('ui_filter_tag_label')}
            options={tagOptions()}
            optionValue="value"
            optionTextValue="label"
            value={tagOptions().find((opt) => opt.value === tagFilter())}
            onChange={(opt: { value: string } | null) =>
              setTagFilter(opt?.value ?? 'all')
            }
          >
            <Select.Trigger class="h-7 text-xs">
              <Select.Value>
                {(state: {
                  selectedOption: () => { label: string } | undefined;
                }) =>
                  state.selectedOption()?.label ?? props.host.ui.t('ui_tag_all')
                }
              </Select.Value>
              <Select.Icon />
            </Select.Trigger>
            <Select.Content portalScope="local">
              <Select.Listbox />
            </Select.Content>
          </Select>
        </div>
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-3 p-3">
        <Card variant="outlined">
          <Card.Body class="flex flex-col gap-2">
            <span class="text-xs font-medium text-ink">
              {props.host.ui.t('ui_form_heading')}
            </span>
            <p class="text-xs text-ink-muted">
              {props.host.ui.t('ui_https_hint')}
            </p>
            <Show when={errorKey()}>
              {(key) => (
                <p
                  role="alert"
                  class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
                  data-testid="references-error"
                >
                  {props.host.ui.t(key())}
                </p>
              )}
            </Show>
            <Input
              size="sm"
              value={title()}
              placeholder="Typography study"
              aria-label={props.host.ui.t('ui_field_title')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setTitle(event.currentTarget.value)}
              data-testid="references-input-title"
            />
            <Input
              size="sm"
              value={imageUrl()}
              placeholder="https://images.example.com/sample.png"
              aria-label={props.host.ui.t('ui_field_url')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setImageUrl(event.currentTarget.value)}
              data-testid="references-input-url"
            />
            <div class="grid grid-cols-2 gap-2">
              <Input
                size="sm"
                value={tagsInput()}
                placeholder="grid, poster"
                aria-label={props.host.ui.t('ui_field_tags')}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setTagsInput(event.currentTarget.value)}
                data-testid="references-input-tags"
              />
              <TextField
                value={note()}
                onChange={(value: string) => setNote(value)}
              >
                <TextField.Input
                  placeholder={props.host.ui.t('ui_field_note')}
                  aria-label={props.host.ui.t('ui_field_note')}
                  data-testid="references-input-note"
                />
              </TextField>
            </div>
            <div class="flex justify-end">
              <Button
                size="sm"
                variant="primary"
                onClick={() => {
                  void handleAdd();
                }}
                data-testid="references-btn-add"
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
          <div
            class="grid grid-cols-2 gap-2.5"
            data-testid="references-gallery"
          >
            <For each={visibleItems()}>
              {(item) => (
                <Card
                  variant="filled"
                  class="overflow-hidden border border-edge"
                  data-testid={`reference-card-${item.id}`}
                >
                  <Card.Media class="border-b border-edge-muted bg-panel">
                    <Show
                      when={isAllowedReferenceUrl(item.imageUrl)}
                      fallback={
                        <Surface class="flex h-28 items-center justify-center p-2 text-xs text-failure-ink">
                          {props.host.ui.t('ui_error_invalid_url')}
                        </Surface>
                      }
                    >
                      <img
                        src={item.imageUrl}
                        alt={item.title}
                        class="h-28 w-full object-cover"
                        loading="lazy"
                        referrerpolicy="no-referrer"
                      />
                    </Show>
                  </Card.Media>
                  <Card.Body class="flex flex-col gap-1.5 text-xs">
                    <div class="flex items-center justify-between gap-2">
                      <span class="truncate font-medium text-ink">
                        {item.title}
                      </span>
                      <Show when={item.pinned}>
                        <Badge size="xs" variant="accent">
                          {props.host.ui.t('ui_badge_pinned')}
                        </Badge>
                      </Show>
                    </div>
                    <Show when={item.note}>
                      <p class="line-clamp-2 text-ink-muted">{item.note}</p>
                    </Show>
                    <Show when={item.tags.length > 0}>
                      <div class="flex flex-wrap gap-1">
                        <For each={item.tags}>
                          {(tag) => (
                            <Badge size="xs" variant="secondary">
                              {tag}
                            </Badge>
                          )}
                        </For>
                      </div>
                    </Show>
                  </Card.Body>
                  <Card.Footer class="flex items-center justify-between gap-1.5">
                    <Button
                      size="xs"
                      variant="outline"
                      onClick={() => setLightboxId(item.id)}
                      data-testid={`reference-preview-btn-${item.id}`}
                    >
                      {props.host.ui.t('ui_action_preview')}
                    </Button>
                    <Button
                      size="xs"
                      variant={item.pinned ? 'secondary' : 'ghost'}
                      onClick={() => {
                        void handleTogglePin(item.id);
                      }}
                      data-testid={`reference-pin-btn-${item.id}`}
                    >
                      {item.pinned
                        ? props.host.ui.t('ui_action_unpin')
                        : props.host.ui.t('ui_action_pin')}
                    </Button>
                  </Card.Footer>
                </Card>
              )}
            </For>
          </div>
        </Show>
      </Panel.Body>

      <Dialog
        open={Boolean(lightboxItem())}
        onOpenChange={(open: boolean) => {
          if (!open) setLightboxId(undefined);
        }}
        position="center"
        aria-label={props.host.ui.t('ui_lightbox_title')}
      >
        <Show when={lightboxItem()}>
          {(item) => (
            <Panel class="max-h-[85vh]" data-testid="references-lightbox">
              <Panel.Header class="justify-between gap-2">
                <Dialog.Title class="truncate text-sm font-semibold text-ink">
                  {item().title}
                </Dialog.Title>
                <Dialog.CloseButton />
              </Panel.Header>
              <Panel.Body scroll class="flex flex-col gap-3 p-4">
                <Show
                  when={isAllowedReferenceUrl(item().imageUrl)}
                  fallback={
                    <p
                      role="alert"
                      class="rounded-md border border-failure/40 bg-failure-bg p-3 text-xs text-failure-ink"
                    >
                      {props.host.ui.t('ui_error_invalid_url')}
                    </p>
                  }
                >
                  <img
                    src={item().imageUrl}
                    alt={item().title}
                    class="max-h-[60vh] w-full rounded-lg object-contain"
                    referrerpolicy="no-referrer"
                  />
                </Show>
                <Show when={item().note}>
                  <Dialog.Description class="text-xs text-ink-muted">
                    {item().note}
                  </Dialog.Description>
                </Show>
                <Show when={item().tags.length > 0}>
                  <div class="flex flex-wrap gap-1">
                    <For each={item().tags}>
                      {(tag) => (
                        <Badge size="xs" variant="secondary">
                          {tag}
                        </Badge>
                      )}
                    </For>
                  </div>
                </Show>
              </Panel.Body>
              <Dialog.Footer class="flex items-center justify-end gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setLightboxId(undefined)}
                >
                  {props.host.ui.t('ui_action_close')}
                </Button>
              </Dialog.Footer>
            </Panel>
          )}
        </Show>
      </Dialog>
    </Panel>
  );
}

export function ReferencesInspector(
  props: SlotProps<'pane-inspector-section'>
): JSX.Element {
  const [items, setItems] = createSignal<ReferenceItem[]>([]);

  createEffect(() => {
    loadReferences(props.host)
      .then((loaded) => {
        if (!props.host.context.signal.aborted) setItems(loaded);
      })
      .catch(() => {});
  });

  const pinnedItems = createMemo(() =>
    filterReferences(items(), {
      scope: 'pinned',
      tag: 'all',
      pinnedFirst: true,
      targetId: props.props.target.id,
    })
  );

  return (
    <Card variant="outlined" data-testid="references-inspector">
      <Card.Header class="flex flex-row items-center justify-between gap-2">
        <span class="text-xs font-medium text-ink">
          {props.host.ui.t('slot_inspector_title')}
        </span>
        <Button
          size="xs"
          variant="ghost"
          onClick={() => {
            void props.host.ui.open('references-panel', props.props.target);
          }}
        >
          {props.host.ui.t('ui_action_open_board')}
        </Button>
      </Card.Header>
      <Card.Body class="flex flex-col gap-1.5 text-xs">
        <Show
          when={pinnedItems().length > 0}
          fallback={
            <p class="text-ink-muted">
              {props.host.ui.t('ui_inspector_empty')}
            </p>
          }
        >
          <For each={pinnedItems()}>
            {(item) => (
              <div class="flex items-center justify-between gap-2 rounded-md border border-edge-muted px-2 py-1">
                <span class="truncate text-ink">{item.title}</span>
                <Badge size="xs" variant="accent">
                  {props.host.ui.t('ui_badge_pinned')}
                </Badge>
              </div>
            )}
          </For>
        </Show>
      </Card.Body>
    </Card>
  );
}

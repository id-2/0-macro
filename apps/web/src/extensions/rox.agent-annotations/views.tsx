// SolidJS UI contributions for `rox.agent-annotations`.
import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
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
  type AnnotationSeverity,
  collectTags,
  countPinsForUrl,
  createPinRecord,
  type ElementAnnotationPin,
  filterPins,
  loadPins,
  savePins,
} from './model';

function severityVariant(
  severity: AnnotationSeverity
): 'secondary' | 'outline' | 'accent' {
  if (severity === 'critical') return 'outline';
  if (severity === 'warning') return 'accent';
  return 'secondary';
}

export function AnnotationsToolbar(
  props: SlotProps<'browser-toolbar-action'>
): JSX.Element {
  const [pins, setPins] = createSignal<ElementAnnotationPin[]>([]);

  createEffect(() => {
    loadPins(props.host)
      .then((loaded) => {
        if (!props.host.context.signal.aborted) setPins(loaded);
      })
      .catch(() => {});
  });

  const matchingCount = createMemo(() =>
    countPinsForUrl(pins(), props.props.targetUrl)
  );

  return (
    <div
      class="flex items-center gap-1.5"
      data-testid="agent-annotations-toolbar"
    >
      <Badge
        size="xs"
        variant={matchingCount() > 0 ? 'accent' : 'secondary'}
        data-testid="agent-annotations-toolbar-count"
      >
        {props.host.ui.t('ui_toolbar_pins', { count: matchingCount() })}
      </Badge>
      <Button
        size="xs"
        variant="ghost"
        onClick={() => {
          void props.host.ui.open('annotations-panel');
          if (props.props.targetUrl) {
            props.host.ui.toast('ui_notice_toolbar_pin', {
              url: props.props.targetUrl,
            });
          }
        }}
        data-testid="agent-annotations-toolbar-pin"
      >
        {props.host.ui.t('ui_toolbar_add')}
      </Button>
    </div>
  );
}

export function AnnotationsPanel(props: ComponentProps): JSX.Element {
  const defaultSeverity = () => {
    const val = String(props.host.settings.get('default-severity') ?? 'info');
    if (val === 'warning' || val === 'critical') return val;
    return 'info';
  };

  const [pins, setPins] = createSignal<ElementAnnotationPin[]>([]);
  const [targetUrl, setTargetUrl] = createSignal('https://example.com');
  const [selector, setSelector] = createSignal('');
  const [comment, setComment] = createSignal('');
  const [severity, setSeverity] = createSignal<AnnotationSeverity>(
    defaultSeverity()
  );
  const [tagsInput, setTagsInput] = createSignal('');
  const [severityFilter, setSeverityFilter] = createSignal<
    AnnotationSeverity | 'all'
  >('all');
  const [tagFilter, setTagFilter] = createSignal<string | 'all'>('all');
  const [editingId, setEditingId] = createSignal<string | undefined>(undefined);
  const [editDraft, setEditDraft] = createSignal('');
  const [errorKey, setErrorKey] = createSignal<string | undefined>(undefined);
  let pinsVersion = 0;

  createEffect(() => {
    const startPinsVersion = pinsVersion;
    loadPins(props.host)
      .then((loaded) => {
        if (
          !props.host.context.signal.aborted &&
          pinsVersion === startPinsVersion
        ) {
          setPins(loaded);
        }
      })
      .catch(() => {});
  });

  const severityFilterOptions = createMemo(() => [
    { value: 'all', label: props.host.ui.t('severity_all') },
    { value: 'info', label: props.host.ui.t('severity_info') },
    { value: 'warning', label: props.host.ui.t('severity_warning') },
    { value: 'critical', label: props.host.ui.t('severity_critical') },
  ]);

  const severityOptions = createMemo(() => [
    { value: 'info', label: props.host.ui.t('severity_info') },
    { value: 'warning', label: props.host.ui.t('severity_warning') },
    { value: 'critical', label: props.host.ui.t('severity_critical') },
  ]);

  const tagFilterOptions = createMemo(() => [
    { value: 'all', label: props.host.ui.t('ui_tag_all') },
    ...collectTags(pins()).map((tag) => ({ value: tag, label: tag })),
  ]);

  const visiblePins = createMemo(() =>
    filterPins(pins(), severityFilter(), tagFilter())
  );

  const handleCreate = async () => {
    setErrorKey(undefined);
    const created = createPinRecord({
      targetUrl: targetUrl(),
      selector: selector(),
      comment: comment(),
      severity: severity(),
      tags: tagsInput(),
    });
    if (!created.ok) {
      setErrorKey(created.errorKey);
      return;
    }
    pinsVersion += 1;
    const next = [created.pin, ...pins()];
    setPins(next);
    setSelector('');
    setComment('');
    setTagsInput('');
    await savePins(props.host, next);
    props.host.ui.toast('ui_notice_created');
  };

  const handleToggleResolved = async (pinId: string, resolved: boolean) => {
    pinsVersion += 1;
    const next = pins().map((pin) =>
      pin.id === pinId
        ? {
            ...pin,
            status: (resolved ? 'resolved' : 'open') as 'open' | 'resolved',
            updatedAt: new Date().toISOString(),
          }
        : pin
    );
    setPins(next);
    await savePins(props.host, next);
  };

  const handleSaveEdit = async (pinId: string) => {
    const text = editDraft().trim();
    if (text.length === 0) {
      setErrorKey('ui_error_empty_comment');
      return;
    }
    setErrorKey(undefined);
    pinsVersion += 1;
    const next = pins().map((pin) =>
      pin.id === pinId
        ? { ...pin, comment: text, updatedAt: new Date().toISOString() }
        : pin
    );
    setPins(next);
    setEditingId(undefined);
    setEditDraft('');
    await savePins(props.host, next);
    props.host.ui.toast('ui_notice_updated');
  };

  return (
    <Panel class="min-h-0 flex-1" data-testid="agent-annotations-panel">
      <Panel.Header class="justify-between gap-2">
        <span class="text-sm font-medium text-ink">
          {props.host.ui.t('panel_title')}
        </span>
        <Badge size="xs" variant="secondary">
          {props.host.ui.t('ui_toolbar_pins', { count: pins().length })}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar class="flex flex-wrap items-center gap-2">
        <div class="min-w-32 flex-1">
          <Select
            aria-label={props.host.ui.t('ui_filter_severity_label')}
            options={severityFilterOptions()}
            optionValue="value"
            optionTextValue="label"
            value={severityFilterOptions().find(
              (opt) => opt.value === severityFilter()
            )}
            onChange={(opt: { value: string } | null) =>
              setSeverityFilter(
                (opt?.value as AnnotationSeverity | 'all') ?? 'all'
              )
            }
          >
            <Select.Trigger class="h-7 text-xs">
              <Select.Value>
                {(state: {
                  selectedOption: () => { label: string } | undefined;
                }) =>
                  state.selectedOption()?.label ??
                  props.host.ui.t('severity_all')
                }
              </Select.Value>
              <Select.Icon />
            </Select.Trigger>
            <Select.Content portalScope="local">
              <Select.Listbox />
            </Select.Content>
          </Select>
        </div>
        <div class="min-w-32 flex-1">
          <Select
            aria-label={props.host.ui.t('ui_filter_tag_label')}
            options={tagFilterOptions()}
            optionValue="value"
            optionTextValue="label"
            value={tagFilterOptions().find((opt) => opt.value === tagFilter())}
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
            <Show when={errorKey()}>
              {(key) => (
                <p
                  role="alert"
                  class="rounded-md border border-failure/40 bg-failure-bg px-2.5 py-1.5 text-xs text-failure-ink"
                  data-testid="agent-annotations-error"
                >
                  {props.host.ui.t(key())}
                </p>
              )}
            </Show>
            <Input
              size="sm"
              value={targetUrl()}
              placeholder="https://example.com"
              aria-label={props.host.ui.t('ui_field_url')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setTargetUrl(event.currentTarget.value)}
              data-testid="annotations-input-url"
            />
            <Input
              size="sm"
              value={selector()}
              placeholder="#hero .cta"
              aria-label={props.host.ui.t('ui_field_selector')}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setSelector(event.currentTarget.value)}
              data-testid="annotations-input-selector"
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
                data-testid="annotations-input-comment"
              />
            </TextField>
            <div class="grid grid-cols-2 gap-2">
              <Select
                aria-label={props.host.ui.t('ui_field_severity')}
                options={severityOptions()}
                optionValue="value"
                optionTextValue="label"
                value={severityOptions().find(
                  (opt) => opt.value === severity()
                )}
                onChange={(opt: { value: string } | null) => {
                  if (opt) setSeverity(opt.value as AnnotationSeverity);
                }}
              >
                <Select.Trigger class="h-7 text-xs">
                  <Select.Value>
                    {(state: {
                      selectedOption: () => { label: string } | undefined;
                    }) =>
                      state.selectedOption()?.label ??
                      props.host.ui.t('severity_info')
                    }
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content portalScope="local">
                  <Select.Listbox />
                </Select.Content>
              </Select>
              <Input
                size="sm"
                value={tagsInput()}
                placeholder="layout, a11y"
                aria-label={props.host.ui.t('ui_field_tags')}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setTagsInput(event.currentTarget.value)}
                data-testid="annotations-input-tags"
              />
            </div>
            <div class="flex justify-end">
              <Button
                size="sm"
                variant="primary"
                onClick={() => {
                  void handleCreate();
                }}
                data-testid="annotations-btn-create"
              >
                {props.host.ui.t('ui_action_create')}
              </Button>
            </div>
          </Card.Body>
        </Card>

        <Show
          when={visiblePins().length > 0}
          fallback={
            <EmptyStatePanel
              centered
              title={props.host.ui.t('ui_empty_title')}
              description={props.host.ui.t('ui_empty_description')}
              class="py-6"
            />
          }
        >
          <div class="flex flex-col gap-2" data-testid="annotations-list">
            <For each={visiblePins()}>
              {(pin) => (
                <Card
                  variant="filled"
                  class="border border-edge"
                  data-testid={`annotation-pin-${pin.id}`}
                >
                  <Card.Header class="flex flex-row items-center justify-between gap-2 border-b border-edge-muted">
                    <span class="truncate text-xs font-medium text-ink">
                      {pin.selector}
                    </span>
                    <div class="flex shrink-0 items-center gap-1.5">
                      <Badge
                        size="xs"
                        variant={severityVariant(pin.severity)}
                        class={
                          pin.severity === 'critical'
                            ? 'border-failure/40 bg-failure-bg text-failure-ink'
                            : pin.severity === 'warning'
                              ? 'border-warning/40 bg-warning-bg text-warning-ink'
                              : undefined
                        }
                      >
                        {props.host.ui.t(`severity_${pin.severity}`)}
                      </Badge>
                      <Badge
                        size="xs"
                        variant={
                          pin.status === 'resolved' ? 'success' : 'outline'
                        }
                      >
                        {props.host.ui.t(`status_${pin.status}`)}
                      </Badge>
                    </div>
                  </Card.Header>
                  <Card.Body class="flex flex-col gap-2 text-xs">
                    <span class="truncate text-ink-muted">{pin.targetUrl}</span>
                    <Show
                      when={editingId() === pin.id}
                      fallback={<p class="text-ink">{pin.comment}</p>}
                    >
                      <div class="flex flex-col gap-1.5">
                        <TextField
                          value={editDraft()}
                          onChange={(value: string) => setEditDraft(value)}
                        >
                          <TextField.TextArea
                            rows={2}
                            aria-label={props.host.ui.t('ui_field_comment')}
                            data-testid={`annotation-edit-input-${pin.id}`}
                          />
                        </TextField>
                        <div class="flex justify-end gap-1.5">
                          <Button
                            size="xs"
                            variant="ghost"
                            onClick={() => {
                              setEditingId(undefined);
                              setEditDraft('');
                            }}
                          >
                            {props.host.ui.t('ui_action_cancel')}
                          </Button>
                          <Button
                            size="xs"
                            variant="primary"
                            onClick={() => {
                              void handleSaveEdit(pin.id);
                            }}
                            data-testid={`annotation-save-btn-${pin.id}`}
                          >
                            {props.host.ui.t('ui_action_save')}
                          </Button>
                        </div>
                      </div>
                    </Show>
                    <Show when={pin.tags.length > 0}>
                      <div class="flex flex-wrap gap-1">
                        <For each={pin.tags}>
                          {(tag) => (
                            <Badge size="xs" variant="secondary">
                              {tag}
                            </Badge>
                          )}
                        </For>
                      </div>
                    </Show>
                  </Card.Body>
                  <Card.Footer class="flex items-center justify-between gap-2">
                    <ToggleSwitch
                      size="sm"
                      checked={pin.status === 'resolved'}
                      label={props.host.ui.t('ui_toggle_resolved')}
                      aria-label={props.host.ui.t('ui_toggle_resolved')}
                      onChange={(checked: boolean) => {
                        void handleToggleResolved(pin.id, checked);
                      }}
                      data-testid={`annotation-resolve-toggle-${pin.id}`}
                    />
                    <Button
                      size="xs"
                      variant="outline"
                      onClick={() => {
                        setEditingId(pin.id);
                        setEditDraft(pin.comment);
                      }}
                      data-testid={`annotation-edit-btn-${pin.id}`}
                    >
                      {props.host.ui.t('ui_action_edit')}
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

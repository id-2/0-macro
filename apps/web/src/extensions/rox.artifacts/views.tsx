// SolidJS views for `rox.artifacts` using @rox-one/extension-sdk/ui.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CountBadge,
  EmptyStatePanel,
  Input,
  Panel,
  Select,
  Tabs,
  useHostTranslate,
} from '@rox-one/extension-sdk/ui';
import { createEffect, createMemo, createSignal, For, Show } from 'solid-js';
import {
  type ArtifactKind,
  filterArtifacts,
  loadArtifacts,
  type PublishedArtifact,
  registerArtifact,
  saveArtifacts,
  validateHttpsArtifactUrl,
} from './model';

export function ArtifactsPanel(props: ComponentProps) {
  const t = useHostTranslate(props.host);
  const [items, setItems] = createSignal<PublishedArtifact[]>([]);
  const [query, setQuery] = createSignal('');
  const [kindFilter, setKindFilter] = createSignal<ArtifactKind | 'all'>('all');
  const [title, setTitle] = createSignal('');
  const [version, setVersion] = createSignal('v1');
  const [kind, setKind] = createSignal<ArtifactKind>('report');
  const [url, setUrl] = createSignal('');
  const [feedback, setFeedback] = createSignal('');

  const kindOptions = createMemo(() => [
    { value: 'report', label: t('kind_report') },
    { value: 'deck', label: t('kind_deck') },
    { value: 'spec', label: t('kind_spec') },
    { value: 'bundle', label: t('kind_bundle') },
  ]);

  let mutationEpoch = 0;

  const hydrate = async () => {
    const epoch = mutationEpoch;
    const loaded = await loadArtifacts(props.host);
    if (!props.host.context.signal.aborted && epoch === mutationEpoch) {
      setItems(loaded);
    }
  };

  createEffect(() => {
    void hydrate();
  });

  const visibleItems = createMemo(() =>
    filterArtifacts(items(), query(), kindFilter())
  );

  const handlePublish = async () => {
    const result = registerArtifact(
      items(),
      {
        title: title(),
        kind: kind(),
        version: version(),
        url: url(),
        scopeId: props.target?.id ?? 'default',
      },
      Date.now()
    );
    if (!result.ok) {
      setFeedback(t(result.reasonKey));
      return;
    }
    mutationEpoch += 1;
    setItems(result.items);
    await saveArtifacts(props.host, result.items);
    setTitle('');
    setVersion('v1');
    setUrl('');
    setFeedback(t('status_added'));
  };

  return (
    <Panel class="flex h-full flex-col gap-3 p-3" data-testid="artifacts-panel">
      <Panel.Header class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-semibold text-ink">
            {t('panel_artifacts_title')}
          </h3>
          <CountBadge count={items().length} variant="neutral" />
        </div>
      </Panel.Header>

      <Panel.Body class="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        <Card variant="outlined" data-testid="artifacts-add-form">
          <Card.Body class="flex flex-col gap-2 p-3">
            <Input
              size="sm"
              aria-label={t('aria_artifact_title')}
              placeholder={t('placeholder_artifact_title')}
              value={title()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setTitle(event.currentTarget.value)}
            />
            <div class="flex flex-wrap items-center gap-2">
              <Select
                options={kindOptions()}
                optionValue="value"
                optionTextValue="label"
                aria-label={t('aria_artifact_kind')}
                value={
                  kindOptions().find((opt) => opt.value === kind()) ??
                  kindOptions()[0]
                }
                onChange={(opt: { value: string; label: string } | null) => {
                  if (
                    opt &&
                    (opt.value === 'report' ||
                      opt.value === 'deck' ||
                      opt.value === 'spec' ||
                      opt.value === 'bundle')
                  ) {
                    setKind(opt.value);
                  }
                }}
              >
                <Select.Trigger class="h-7 w-32 text-xs">
                  <Select.Value>
                    {(state?: {
                      selectedOption?: () => { value: string; label: string };
                    }) => state?.selectedOption?.()?.label}
                  </Select.Value>
                  <Select.Icon />
                </Select.Trigger>
                <Select.Content>
                  <Select.Listbox />
                </Select.Content>
              </Select>
              <Input
                size="sm"
                aria-label={t('aria_artifact_version')}
                placeholder="v1"
                value={version()}
                onInput={(
                  event: InputEvent & { currentTarget: HTMLInputElement }
                ) => setVersion(event.currentTarget.value)}
              />
            </div>
            <Input
              size="sm"
              aria-label={t('aria_artifact_url')}
              placeholder={t('placeholder_artifact_url')}
              value={url()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setUrl(event.currentTarget.value)}
            />
            <div class="flex items-center gap-2">
              <Button
                size="xs"
                variant="primary"
                onClick={() => {
                  void handlePublish();
                }}
              >
                {t('action_publish')}
              </Button>
              <Show when={feedback()}>
                <span
                  class="text-xs text-ink-muted"
                  role="status"
                  data-testid="artifacts-feedback"
                >
                  {feedback()}
                </span>
              </Show>
            </div>
          </Card.Body>
        </Card>

        <div class="flex flex-wrap items-center gap-2">
          <Tabs
            aria-label={t('aria_filter_kind')}
            size="xs"
            value={kindFilter()}
            onChange={(value: ArtifactKind | 'all') => setKindFilter(value)}
            options={[
              { value: 'all', label: t('filter_all') },
              { value: 'report', label: t('kind_report') },
              { value: 'deck', label: t('kind_deck') },
              { value: 'spec', label: t('kind_spec') },
              { value: 'bundle', label: t('kind_bundle') },
            ]}
          />
          <div class="min-w-40 flex-1">
            <Input
              size="sm"
              type="search"
              aria-label={t('aria_search_artifacts')}
              placeholder={t('placeholder_search')}
              value={query()}
              onInput={(
                event: InputEvent & { currentTarget: HTMLInputElement }
              ) => setQuery(event.currentTarget.value)}
            />
          </div>
        </div>

        <Show
          when={visibleItems().length > 0}
          fallback={
            <EmptyStatePanel centered title={t('empty_title')}>
              <p class="text-xs text-ink-muted">{t('empty_body')}</p>
            </EmptyStatePanel>
          }
        >
          <div class="flex flex-col gap-2" data-testid="artifacts-list">
            <For each={visibleItems()}>
              {(item) => {
                const safeUrl = () => validateHttpsArtifactUrl(item.url);
                return (
                  <Card
                    variant="outlined"
                    class="border-edge-muted bg-panel"
                    data-testid={`artifact-item-${item.id}`}
                  >
                    <Card.Body class="flex flex-col gap-1.5 p-2.5 text-xs">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="font-semibold text-ink">{item.title}</span>
                        <Badge variant="outline" size="xs">
                          {t(`kind_${item.kind}`)}
                        </Badge>
                        <Badge variant="outline" size="xs">
                          {item.version}
                        </Badge>
                      </div>
                      <Show
                        when={safeUrl()}
                        fallback={
                          <span class="text-ink-muted">
                            {t('error_https_only')}
                          </span>
                        }
                      >
                        {(href) => (
                          <a
                            href={href()}
                            rel="noopener noreferrer"
                            target="_blank"
                            class="truncate text-ink-muted underline"
                          >
                            {href()}
                          </a>
                        )}
                      </Show>
                    </Card.Body>
                  </Card>
                );
              }}
            </For>
          </div>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function ArtifactsMetaSlot(props: SlotProps<'chat-message-meta'>) {
  const t = useHostTranslate(props.host);
  const [count, setCount] = createSignal(0);

  createEffect(() => {
    const scope = props.props.conversationId;
    if (!props.host.permissions.has('messages.read')) {
      setCount(0);
      return;
    }
    void loadArtifacts(props.host).then((all) => {
      if (!props.host.context.signal.aborted) {
        const matched = all.filter((item) => item.scopeId === scope).length;
        setCount(matched);
      }
    });
  });

  return (
    <Show when={count() > 0}>
      <Badge variant="outline" size="xs" data-testid="artifacts-meta-badge">
        {t('badge_artifacts_count', { count: count() })}
      </Badge>
    </Show>
  );
}

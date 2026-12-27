import { For, Show } from 'solid-js';
import { createComposerSourceGroups } from './composer-sources';

/**
 * Banners packages put above a composer: one line per `composerSource` with
 * role `banner`, from its first row. The host draws it; a source that fails
 * or answers late shows nothing, and the composer never waits for it.
 */
export function ComposerSourceBanner(props: {
  sessionId?: string;
  channelId?: string;
}) {
  const sources = createComposerSourceGroups({
    role: 'banner',
    query: () => '',
    open: () => true,
    sessionId: () => props.sessionId,
  });
  const banners = () =>
    sources
      .groups()
      .flatMap((group) =>
        group.status === 'ready' && group.rows[0]
          ? [{ key: group.key, title: group.title, row: group.rows[0] }]
          : []
      );
  return (
    <Show when={banners().length > 0}>
      <div
        class="flex flex-col gap-1"
        data-composer-banners
        data-channel-id={props.channelId}
      >
        <For each={banners()}>
          {(banner) => (
            <div
              role="status"
              data-slot="composer-banner"
              data-extension={banner.key}
              class="flex min-w-0 items-center gap-2 rounded-lg bg-ink/5 px-3 py-1.5 text-xs text-ink-muted"
            >
              <span class="shrink-0 font-medium text-ink">{banner.title}</span>
              <span class="min-w-0 truncate">{banner.row.label}</span>
              <Show when={banner.row.detail}>
                {(detail) => (
                  <span class="min-w-0 truncate text-ink-extra-muted">
                    {detail()}
                  </span>
                )}
              </Show>
            </div>
          )}
        </For>
      </div>
    </Show>
  );
}

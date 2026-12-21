import { Badge } from '@ui';
import { createMemo, For, Match, Show, Switch } from 'solid-js';
import { parseMarkdownBlocks } from '../core/skills-catalog';

export function SkillMarkdownPreview(props: { markdownBody: string }) {
  const parsed = createMemo(() => parseMarkdownBlocks(props.markdownBody));

  return (
    <div class="flex flex-col gap-3">
      <Show when={parsed().frontmatterEntries.length > 0}>
        <div class="flex flex-wrap items-center gap-1.5 rounded-lg border border-edge-subtle bg-surface-subtle px-3 py-2">
          <For each={parsed().frontmatterEntries}>
            {([key, value]) => (
              <Badge size="sm" variant="secondary">
                {key}: {value}
              </Badge>
            )}
          </For>
        </div>
      </Show>

      <div class="flex flex-col gap-2.5 text-sm leading-relaxed text-ink">
        <For each={parsed().blocks}>
          {(block) => (
            <Switch>
              <Match when={block.kind === 'heading' && block}>
                {(heading) => (
                  <Show
                    when={heading().level === 1}
                    fallback={
                      <h4 class="mt-1 text-sm font-semibold text-ink">
                        {heading().text}
                      </h4>
                    }
                  >
                    <h3 class="text-base font-semibold text-ink">
                      {heading().text}
                    </h3>
                  </Show>
                )}
              </Match>

              <Match when={block.kind === 'unordered-list' && block}>
                {(list) => (
                  <ul class="list-disc space-y-1 pl-5 text-sm text-ink">
                    <For each={list().items}>{(item) => <li>{item}</li>}</For>
                  </ul>
                )}
              </Match>

              <Match when={block.kind === 'ordered-list' && block}>
                {(list) => (
                  <ol class="list-decimal space-y-1 pl-5 text-sm text-ink">
                    <For each={list().items}>{(item) => <li>{item}</li>}</For>
                  </ol>
                )}
              </Match>

              <Match when={block.kind === 'code' && block}>
                {(codeBlock) => (
                  <pre class="overflow-x-auto rounded-lg border border-edge-subtle bg-surface-subtle p-3 font-mono text-xs text-ink">
                    <code>{codeBlock().code}</code>
                  </pre>
                )}
              </Match>

              <Match when={block.kind === 'paragraph' && block}>
                {(paragraph) => (
                  <p class="text-sm text-ink">{paragraph().text}</p>
                )}
              </Match>
            </Switch>
          )}
        </For>
      </div>
    </div>
  );
}

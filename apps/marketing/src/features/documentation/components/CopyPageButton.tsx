import Check from '@icon/system/regular/check.svg';
import Copy from '@phosphor/copy.svg';
import { createSignal, Match, onCleanup, Switch } from 'solid-js';

async function pageMarkdown(slug: string): Promise<Blob> {
  const response = await fetch(`/docs/${slug}.md`);
  if (!response.ok) throw new Error(`Guide source: HTTP ${response.status}`);
  return new Blob([await response.text()], { type: 'text/plain' });
}

/** Copies the guide as Markdown, ready to paste into a chat with an agent. */
export function CopyPageButton(props: { slug: string }) {
  const [state, setState] = createSignal<'idle' | 'copied' | 'failed'>('idle');
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  const copy = async () => {
    clearTimeout(timer);
    try {
      // The clipboard takes the promise, so the click still counts as the
      // reader's permission while the text loads.
      await navigator.clipboard.write([
        new ClipboardItem({ 'text/plain': pageMarkdown(props.slug) }),
      ]);
      setState('copied');
    } catch (error) {
      console.error('Unable to copy the guide', error);
      setState('failed');
    }
    timer = setTimeout(() => setState('idle'), 2500);
  };
  return (
    <button type="button" class="docs-copy" onClick={copy}>
      <Switch fallback={<Copy width="16" height="16" aria-hidden="true" />}>
        <Match when={state() === 'copied'}>
          <Check width="16" height="16" aria-hidden="true" />
        </Match>
      </Switch>
      <span aria-live="polite">
        {state() === 'copied'
          ? 'Скопировано'
          : state() === 'failed'
            ? 'Не удалось скопировать'
            : 'Скопировать страницу'}
      </span>
    </button>
  );
}

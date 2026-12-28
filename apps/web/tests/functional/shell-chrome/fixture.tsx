import { MobileTopEdgeFade } from '@components/app/mobile/MobileEdgeFade';
import { toast } from '@core/component/Toast/Toast';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { createResource, createSignal, Show, Suspense } from 'solid-js';
import { render } from 'solid-js/web';
import '../../../src/index.css';

/** A pane with its own boundary is ready while the app around it still loads,
 * so its effects run before the pane is in the document. */
function LoadingApp() {
  const [title] = createResource(async () => {
    await new Promise((resolve) => setTimeout(resolve, 100));
    return 'Pane';
  });
  return (
    <main class="relative h-60">
      <Suspense>
        <MobileTopEdgeFade />
      </Suspense>
      <h1>{title()}</h1>
    </main>
  );
}

/** A notice that stays open on a page whose composer holds the corner. The
 * tab beside it can be parked, as the split layout parks one left behind. */
function ComposerPage() {
  toast.custom(
    { title: 'Reconnect', content: () => 'Sync stopped.', actions: [] },
    { persistent: true, region: 'prompt-region' }
  );
  const [parked, setParked] = createSignal(false);
  const [lines, setLines] = createSignal(1);
  return (
    <>
      <button type="button" onClick={() => setParked(!parked())}>
        Switch tab
      </button>
      <button type="button" onClick={() => setLines(8)}>
        Write more
      </button>
      <div
        class="fixed inset-0 -z-1"
        classList={{ 'invisible [content-visibility:hidden]': parked() }}
        inert={parked()}
      >
        <div
          data-holds-prompts
          class="absolute right-4 bottom-2 flex w-150 items-start justify-end"
          style={{ height: `${lines() * 32}px` }}
        >
          <button type="button">Send</button>
        </div>
      </div>
      <ToastRegion />
    </>
  );
}

const scene = new URLSearchParams(location.search).get('scene');
const root = document.getElementById('root');
if (!root) throw new Error('The fixture page has no #root');
render(
  () => (
    <QueryClientProvider client={new QueryClient()}>
      <Suspense fallback={<p>Loading</p>}>
        <Show when={scene === 'composer'} fallback={<LoadingApp />}>
          <ComposerPage />
        </Show>
      </Suspense>
    </QueryClientProvider>
  ),
  root
);

import { MobileTopEdgeFade } from '@components/app/mobile/MobileEdgeFade';
import { createResource, Suspense } from 'solid-js';
import { render } from 'solid-js/web';
import '../../../src/index.css';

/** A pane with its own boundary is ready while the app around it still loads,
 * so its effects run before the pane is in the document. */
function App() {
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

const root = document.getElementById('root');
if (!root) throw new Error('The fixture page has no #root');
render(
  () => (
    <Suspense fallback={<p>Loading</p>}>
      <App />
    </Suspense>
  ),
  root
);

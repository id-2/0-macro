type Direction = 'upload' | 'download';
type Outcome = 'success' | 'error' | 'cancel';
export type TransferState = Direction | 'idle' | 'success' | 'error';

// These counts belong to the document's transfers, not to a particular route.
// Closing a tab ends the registry. Remounting a view must not lose a transfer.
const counts = { download: 0, upload: 0 };
const events = new EventTarget();
let result: TransferState = 'idle';

/** Read-only snapshot for status surfaces that need both directions. */
export function transferCounts() {
  return { uploads: counts.upload, downloads: counts.download };
}

function current(): TransferState {
  if (counts.download) return 'download';
  if (counts.upload) return 'upload';
  return result;
}

export function beginRoxTransfer(direction: Direction) {
  let finished = false;
  if (!counts.upload && !counts.download) result = 'idle';
  counts[direction]++;
  events.dispatchEvent(new Event('change'));
  return (outcome: Outcome = 'cancel') => {
    if (finished) return;
    finished = true;
    counts[direction]--;
    if (outcome === 'error') result = 'error';
    if (outcome === 'success' && result !== 'error') result = 'success';
    events.dispatchEvent(new Event('change'));
  };
}

/** A failure wins over success in a batch, but never hides an active job. */
export function observeTransfers(render: (state: TransferState) => void) {
  let timeout: ReturnType<typeof setTimeout> | undefined;
  function refresh() {
    clearTimeout(timeout);
    const state = current();
    render(state);
    if (state === 'error' || state === 'success') {
      timeout = setTimeout(
        () => render('idle'),
        state === 'error' ? 2400 : 1000
      );
    }
  }
  events.addEventListener('change', refresh);
  if (counts.download || counts.upload) refresh();
  return () => {
    events.removeEventListener('change', refresh);
    clearTimeout(timeout);
  };
}

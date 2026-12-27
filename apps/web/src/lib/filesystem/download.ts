import { toast } from '@core/component/Toast/Toast';
import { exportAndroidFileWithProgress } from '@core/mobile/exportAndroidFileWithProgress';
import { isPlatform } from '@core/util/platform';
import { beginRoxTransfer } from '@core/util/rox-activity';

/**
 * Hands a Blob to the platform's save flow. Browsers download immediately;
 * Android opens a save dialog. `saved` is false when the user cancels or the
 * save fails; failures are already reported with a toast, so callers only
 * need the outcome to decide what happens next.
 */
export async function downloadFile(
  blob: Blob,
  name: string,
  options?: { trackedByController: boolean }
): Promise<{ saved: boolean }> {
  // Standalone exports bypass the file viewer's download controller.
  const finish = options?.trackedByController
    ? undefined
    : beginRoxTransfer('download');
  try {
    if (isPlatform('android')) {
      const { canceled } = await exportAndroidFileWithProgress(blob, name);
      finish?.(canceled ? 'cancel' : 'success');
      return { saved: !canceled };
    }
    downloadWithAnchor(blob, name);
    finish?.('success');
    return { saved: true };
  } catch (error) {
    finish?.('error');
    console.error('Unable to save file', error);
    toast.failure('Unable to save file');
    return { saved: false };
  }
}

function downloadWithAnchor(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  let anchor: HTMLAnchorElement | null = null;
  try {
    anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = name;
    anchor.ariaLabel = 'hidden-download-link';
    anchor.style.display = 'none';

    document.body.appendChild(anchor);
    anchor.click();
  } finally {
    // Clean up even if an error occurs
    if (anchor != null) {
      document.body.removeChild(anchor);
    }
    URL.revokeObjectURL(url);
  }
}

import { Button } from '@ui';
import { createEffect, createSignal, onCleanup, Show, untrack } from 'solid-js';
import {
  archiveType,
  type ChatExportJob,
  pollAgentSetup,
} from '../agent-setup';
import { agentSetupApi, SetupRequestError } from '../agent-setup-api';
import { setupCopy } from '../agent-setup-copy';

export function AgentSetupArchive(props: { runId: string; writable: boolean }) {
  const copy = setupCopy;
  const [file, setFile] = createSignal<File>();
  const [job, setJob] = createSignal<ChatExportJob | null>();
  const [uploading, setUploading] = createSignal(false);
  const [uploadError, setUploadError] = createSignal('');
  const [readError, setReadError] = createSignal(false);
  let upload: AbortController | undefined;
  let input!: HTMLInputElement;
  onCleanup(() => upload?.abort());

  createEffect(() => {
    if (uploading()) return;
    const runId = props.runId;
    // Query the account-owned latest job on open; only read by ID thereafter.
    let jobId = untrack(job)?.jobId;
    // Holding the ID in this closure keeps content updates from restarting the poll.
    onCleanup(
      pollAgentSetup(
        async (signal) =>
          jobId
            ? agentSetupApi.exportProgress(jobId, signal)
            : (await agentSetupApi.latestExport(runId, signal)).job,
        (value) => {
          jobId = value?.jobId;
          setJob(value);
          setReadError(false);
          return value?.status === 'queued' || value?.status === 'processing';
        },
        () => {
          setReadError(true);
          return true;
        }
      )
    );
  });

  async function submit() {
    const selected = file();
    if (!selected || uploading() || !props.writable) return;
    const contentType = archiveType(selected);
    if (!contentType) {
      setUploadError(copy().uploadRejected);
      return;
    }
    const controller = new AbortController();
    upload = controller;
    setUploading(true);
    setUploadError('');
    try {
      const value = await agentSetupApi.uploadExport(
        props.runId,
        selected,
        contentType,
        controller.signal
      );
      if (controller.signal.aborted) return;
      setJob(value);
      setFile(undefined);
      input.value = '';
    } catch (error) {
      if (controller.signal.aborted) return;
      setUploadError(
        error instanceof SetupRequestError && error.status === 429
          ? copy().tooMany
          : copy().uploadFailed
      );
    } finally {
      upload = undefined;
      if (!controller.signal.aborted) setUploading(false);
    }
  }

  return (
    <section class="grid gap-2 border-t border-edge-muted pt-3">
      <h3 class="font-medium">{copy().uploadTitle}</h3>
      <Show when={props.writable}>
        <p class="text-ink-muted">{copy().uploadHelp}</p>
        <form
          class="flex flex-wrap items-center gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            void submit();
          }}
        >
          <input
            ref={input}
            type="file"
            accept=".zip,.json"
            aria-label={copy().uploadFile}
            class="min-w-0 max-w-full text-sm file:mr-2 file:cursor-pointer file:rounded-md file:border file:border-edge-muted file:bg-surface-subtle file:px-2 file:py-1.5 file:text-ink"
            onChange={(event) => {
              setFile(event.currentTarget.files?.[0]);
              setUploadError('');
            }}
          />
          <Button
            type="submit"
            size="sm"
            variant="secondary"
            disabled={
              !file() ||
              job() === undefined ||
              uploading() ||
              job()?.status === 'queued' ||
              job()?.status === 'processing'
            }
          >
            {copy().uploadButton}
          </Button>
        </form>
      </Show>
      <Show when={uploading()}>
        <p role="status">{copy().uploading}</p>
      </Show>
      <Show when={uploadError()}>
        <p role="alert">{uploadError()}</p>
      </Show>
      <Show when={readError()}>
        <p role="status">{copy().uploadProgressFailed}</p>
      </Show>
      <Show when={job()}>
        {(current) => {
          const labels = () => ({
            queued: copy().uploadQueued,
            processing: copy().uploadProcessing,
            complete: copy().uploadComplete,
            failed: copy().uploadFailed,
          });
          return (
            <div role="status" class="grid gap-1">
              <span class="font-medium">{labels()[current().status]}</span>
              <Show
                when={
                  current().status === 'processing' ||
                  current().status === 'queued'
                }
              >
                <Show
                  when={current().total}
                  fallback={
                    <progress class="w-full" aria-label={copy().processed} />
                  }
                >
                  {(total) => (
                    <progress
                      class="w-full"
                      aria-label={copy().processed}
                      max={total()}
                      value={current().processed}
                    />
                  )}
                </Show>
              </Show>
              <p class="text-ink-muted tabular-nums">
                {copy().processed}: {current().processed}
                {current().total !== null ? ` / ${current().total}` : ''}
                {' · '}
                {copy().imported}: {current().imported}
                {' · '}
                {copy().duplicates}: {current().duplicates}
              </p>
            </div>
          );
        }}
      </Show>
    </section>
  );
}

import { t } from '@app/lib/i18n';
import DownloadSimpleIcon from '@icon/system/regular/download-simple.svg';
import LinkIcon from '@icon/system/regular/link.svg';
import type { EmlParsedHeaders } from '@service-storage/generated/schemas/emlParsedHeaders';
import { Skeleton } from '@ui/components/Skeleton';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Match,
  onCleanup,
  Show,
  Switch,
} from 'solid-js';
import {
  type KbMarkdownBlock,
  type KbMarkdownInline,
  parseKbMarkdown,
  resolveBlobDownloadMime,
  resolveKbPreviewKind,
} from '../core/kb-preview';

export interface KbRichPreviewProps {
  recordId: string;
  fileName: string;
  fileType: string;
  mimeType?: string | null;
  uploaded?: boolean;
  extractedText: string;
  emlHeaders?: EmlParsedHeaders | null;
  blobBytes?: Uint8Array | null;
  blobPending?: boolean;
  blobError?: boolean;
  onOpenKbRecord?: (recordId: string) => void;
}

function renderInlines(
  inlines: readonly KbMarkdownInline[],
  onOpenKbRecord?: (recordId: string) => void
): JSX.Element {
  return (
    <For each={inlines}>
      {(token) => (
        <Switch>
          <Match when={token.kind === 'text' && token}>
            {(tok) => <span>{tok().text}</span>}
          </Match>
          <Match when={token.kind === 'code' && token}>
            {(tok) => (
              <code class="rounded bg-surface-muted px-1 py-0.5 font-mono text-[11px] text-ink">
                {tok().text}
              </code>
            )}
          </Match>
          <Match when={token.kind === 'strong' && token}>
            {(tok) => <strong class="font-semibold">{tok().text}</strong>}
          </Match>
          <Match when={token.kind === 'em' && token}>
            {(tok) => <em class="italic">{tok().text}</em>}
          </Match>
          <Match when={token.kind === 'kb-link' && token}>
            {(tok) => (
              <button
                type="button"
                data-testid={`kb-md-link-${tok().recordId}`}
                onClick={() => onOpenKbRecord?.(tok().recordId)}
                class="inline-flex items-center gap-1 rounded px-1 text-accent underline underline-offset-2 hover:bg-surface-hover"
              >
                <LinkIcon class="size-3 shrink-0" />
                <span>{tok().label}</span>
              </button>
            )}
          </Match>
          <Match when={token.kind === 'external-link' && token}>
            {(tok) => (
              <a
                href={tok().href}
                target="_blank"
                rel="noopener noreferrer"
                class="text-accent underline underline-offset-2"
              >
                {tok().label}
              </a>
            )}
          </Match>
        </Switch>
      )}
    </For>
  );
}

function renderMarkdownBlock(
  block: KbMarkdownBlock,
  onOpenKbRecord?: (recordId: string) => void
): JSX.Element {
  switch (block.kind) {
    case 'heading': {
      const content = renderInlines(block.inlines, onOpenKbRecord);
      if (block.level === 1) {
        return <h1 class="text-base font-semibold text-ink">{content}</h1>;
      }
      if (block.level === 2) {
        return <h2 class="text-sm font-semibold text-ink">{content}</h2>;
      }
      return <h3 class="text-xs font-semibold text-ink">{content}</h3>;
    }
    case 'paragraph':
      return (
        <p class="leading-relaxed text-ink">
          {renderInlines(block.inlines, onOpenKbRecord)}
        </p>
      );
    case 'code':
      return (
        <pre class="overflow-x-auto rounded-md border border-edge-subtle bg-surface-muted p-2.5 font-mono text-[11px] leading-relaxed text-ink">
          <code>{block.code}</code>
        </pre>
      );
    case 'blockquote':
      return (
        <blockquote class="border-l-2 border-edge pl-3 italic text-ink-muted">
          {renderInlines(block.inlines, onOpenKbRecord)}
        </blockquote>
      );
    case 'unordered-list':
      return (
        <ul class="list-disc space-y-1 pl-5 text-ink">
          <For each={block.items}>
            {(item) => <li>{renderInlines(item, onOpenKbRecord)}</li>}
          </For>
        </ul>
      );
    case 'ordered-list':
      return (
        <ol class="list-decimal space-y-1 pl-5 text-ink">
          <For each={block.items}>
            {(item) => <li>{renderInlines(item, onOpenKbRecord)}</li>}
          </For>
        </ol>
      );
    case 'hr':
      return <hr class="border-edge-subtle" />;
  }
}

export function KbRichPreview(props: KbRichPreviewProps) {
  const [blobUrl, setBlobUrl] = createSignal<string | undefined>(undefined);

  createEffect(() => {
    const bytes = props.blobBytes;
    const mime = resolveBlobDownloadMime(props.fileType, props.mimeType);
    if (!bytes || bytes.byteLength === 0) {
      setBlobUrl(undefined);
      return;
    }
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const url = URL.createObjectURL(new Blob([copy], { type: mime }));
    setBlobUrl(url);
    onCleanup(() => {
      URL.revokeObjectURL(url);
    });
  });

  const previewKind = createMemo(() =>
    resolveKbPreviewKind({
      fileType: props.fileType,
      mimeType: props.mimeType,
      uploaded: props.uploaded,
      hasEmlHeaders: Boolean(props.emlHeaders),
    })
  );

  const markdownSource = createMemo(() => {
    if (previewKind() !== 'markdown') return '';
    if (props.blobBytes && props.blobBytes.byteLength > 0) {
      return new TextDecoder().decode(props.blobBytes);
    }
    return props.extractedText;
  });

  const markdownBlocks = createMemo(() =>
    previewKind() === 'markdown' ? parseKbMarkdown(markdownSource()) : []
  );

  const renderPlainTextFallback = () => (
    <Show
      when={props.extractedText.trim().length > 0}
      fallback={
        <p class="text-ink-muted" data-testid="kb-preview-empty">
          {t('kb.inspectorEmptyPreview')}
        </p>
      }
    >
      <pre
        data-testid="kb-preview-plain-text"
        class="whitespace-pre-wrap break-words font-sans text-xs leading-relaxed text-ink"
      >
        {props.extractedText}
      </pre>
    </Show>
  );

  return (
    <div class="flex flex-col gap-3" data-testid="kb-preview-content">
      <Show when={blobUrl()}>
        {(url) => (
          <div class="flex items-center justify-end">
            <a
              href={url()}
              download={props.fileName || `kb-${props.recordId}`}
              data-testid="kb-download-original-link"
              class="inline-flex items-center gap-1.5 rounded-md border border-edge-subtle bg-surface-subtle px-2.5 py-1 text-xs font-medium text-ink transition-colors hover:bg-surface-hover"
            >
              <DownloadSimpleIcon class="size-3.5" />
              <span>{t('kb.actionDownloadOriginal')}</span>
            </a>
          </div>
        )}
      </Show>

      <Show when={props.emlHeaders}>
        {(eml) => (
          <div
            class="rounded-md border border-edge-subtle bg-surface-muted p-2.5"
            data-testid="kb-preview-eml-headers"
          >
            <dl class="grid grid-cols-[90px_1fr] gap-y-1 text-xs">
              <dt class="text-ink-muted">{t('kb.inspectorEmlSubject')}</dt>
              <dd class="font-medium text-ink">{eml().subject ?? '-'}</dd>
              <dt class="text-ink-muted">{t('kb.inspectorEmlFrom')}</dt>
              <dd class="text-ink">{eml().from ?? '-'}</dd>
              <dt class="text-ink-muted">{t('kb.inspectorEmlTo')}</dt>
              <dd class="text-ink">{eml().to ?? '-'}</dd>
              <dt class="text-ink-muted">{t('kb.inspectorEmlDate')}</dt>
              <dd class="text-ink">{eml().date ?? '-'}</dd>
              <dt class="text-ink-muted">{t('kb.inspectorEmlMessageId')}</dt>
              <dd class="truncate font-mono text-[11px] text-ink-muted">
                {eml().messageId ?? '-'}
              </dd>
            </dl>
          </div>
        )}
      </Show>

      <Switch fallback={renderPlainTextFallback()}>
        <Match when={previewKind() === 'pdf'}>
          <Switch fallback={renderPlainTextFallback()}>
            <Match when={props.blobPending && !blobUrl()}>
              <Skeleton.Root label={t('common.loading')}>
                <Skeleton.Box class="h-72 w-full" />
              </Skeleton.Root>
            </Match>
            <Match when={blobUrl()}>
              {(url) => (
                <div class="flex flex-col gap-2">
                  <object
                    data={url()}
                    type="application/pdf"
                    aria-label={props.fileName}
                    data-testid="kb-preview-pdf-object"
                    class="h-96 w-full rounded-md border border-edge-subtle bg-surface-muted"
                  >
                    <iframe
                      src={url()}
                      title={props.fileName}
                      data-testid="kb-preview-pdf-iframe"
                      class="h-96 w-full rounded-md border-0"
                    />
                  </object>
                </div>
              )}
            </Match>
            <Match when={props.blobError}>
              <div class="flex flex-col gap-2">
                <p class="text-[11px] text-ink-muted">
                  {t('kb.previewBlobUnavailable')}
                </p>
                {renderPlainTextFallback()}
              </div>
            </Match>
          </Switch>
        </Match>

        <Match when={previewKind() === 'image'}>
          <Switch fallback={renderPlainTextFallback()}>
            <Match when={props.blobPending && !blobUrl()}>
              <Skeleton.Root label={t('common.loading')}>
                <Skeleton.Box class="h-56 w-full" />
              </Skeleton.Root>
            </Match>
            <Match when={blobUrl()}>
              {(url) => (
                <div class="flex justify-center rounded-md border border-edge-subtle bg-surface-muted p-2">
                  <img
                    src={url()}
                    alt={props.fileName}
                    data-testid="kb-preview-image"
                    class="max-h-96 max-w-full rounded object-contain"
                  />
                </div>
              )}
            </Match>
            <Match when={props.blobError}>
              <div class="flex flex-col gap-2">
                <p class="text-[11px] text-ink-muted">
                  {t('kb.previewBlobUnavailable')}
                </p>
                {renderPlainTextFallback()}
              </div>
            </Match>
          </Switch>
        </Match>

        <Match when={previewKind() === 'markdown'}>
          <Show
            when={markdownBlocks().length > 0}
            fallback={renderPlainTextFallback()}
          >
            <article
              data-testid="kb-preview-markdown"
              class="flex flex-col gap-2.5 rounded-md border border-edge-subtle bg-surface p-3 text-xs"
            >
              <For each={markdownBlocks()}>
                {(block) => renderMarkdownBlock(block, props.onOpenKbRecord)}
              </For>
            </article>
          </Show>
        </Match>
      </Switch>
    </div>
  );
}

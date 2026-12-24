import { BlockViewEmbed } from '@app/features/block-md/component/BlockViewEmbed';
import { t } from '@app/lib/i18n';
import {
  type CollabMarkdownControls,
  CollabMarkdownEditor,
} from '@core/collab-surface/CollabMarkdownEditor';
import type { LexicalEditor } from 'lexical';
import { createSignal, onCleanup, onMount, Show } from 'solid-js';
import { type SourceConnection, SourceDocument } from './SourceDocument';

function Message(props: { text: string }) {
  return (
    <p role="status" class="p-3 text-sm text-ink-muted">
      {props.text}
    </p>
  );
}

/**
 * A saved view of another document's blocks, live and read-only. The host
 * keeps only the document's id and the view's name, so the content follows
 * each viewer's own access to the source.
 */
export function BlockViewPreview(props: { documentId: string; name: string }) {
  // Load only once on screen: the source document renders hidden below, and
  // the views embedded in it must not open their own sources.
  const [visible, setVisible] = createSignal(false);
  let root!: HTMLDivElement;
  onMount(() => {
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      setVisible(true);
      observer.disconnect();
    });
    observer.observe(root);
    onCleanup(() => observer.disconnect());
  });
  return (
    <div ref={root} class="flex size-full min-h-24 flex-col">
      <Show
        when={visible()}
        fallback={<Message text={t('markdownEditor.embedLoading')} />}
      >
        <SourceDocument
          documentId={props.documentId}
          placeholder={(state) => (
            <Message
              text={
                state === 'loading'
                  ? t('markdownEditor.embedLoading')
                  : t('markdownEditor.embedNoAccess')
              }
            />
          )}
        >
          {(source) => (
            <SourceView
              documentId={props.documentId}
              name={props.name}
              source={source}
            />
          )}
        </SourceDocument>
      </Show>
    </div>
  );
}

function SourceView(props: {
  documentId: string;
  name: string;
  source: SourceConnection;
}) {
  const [editor, setEditor] = createSignal<LexicalEditor>();
  let controls!: CollabMarkdownControls;
  return (
    <>
      <div class="hidden">
        <CollabMarkdownEditor
          sourceId={props.documentId}
          sourceBlockName="md"
          session={props.source.session}
          canEdit={() => false}
          namespace="block-view-embed"
          onControls={(next) => {
            controls = next;
          }}
          onReady={() => setEditor(controls.getLexical())}
        />
      </div>
      <Show
        when={editor()}
        fallback={<Message text={t('markdownEditor.embedLoading')} />}
      >
        {(ready) => (
          <BlockViewEmbed
            editor={ready()}
            documentId={props.documentId}
            name={props.name}
          />
        )}
      </Show>
    </>
  );
}

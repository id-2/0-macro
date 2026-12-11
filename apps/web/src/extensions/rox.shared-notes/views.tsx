// SolidJS views for `rox.shared-notes`.
import type { ChatCardProps, ComponentProps } from '@macro-inc/extension-sdk';
import { createResource, For, Show } from 'solid-js';
import {
  computeBlockDiff,
  listProposals,
  loadNote,
  type NoteProposal,
} from './model';

export interface NoteCardPayload {
  readonly documentId: string;
  readonly proposal?: NoteProposal;
}

export function ProposalsPanel(props: ComponentProps) {
  const docId = () => props.target?.id ?? '';
  const [proposals] = createResource(docId, async (id) =>
    id ? listProposals(props.host, id) : []
  );
  const [note] = createResource(docId, async (id) =>
    id ? loadNote(props.host, id) : undefined
  );

  return (
    <section data-ext-panel="rox.shared-notes/proposals-panel">
      <h3>{props.host.ui.t('panel_proposals')}</h3>
      <Show when={note()}>{(n) => <p data-note-title>{n().title}</p>}</Show>
      <Show
        when={(proposals() ?? []).length > 0}
        fallback={<p data-empty>{props.host.ui.t('ui_empty')}</p>}
      >
        <ul>
          <For each={proposals() ?? []}>
            {(item) => (
              <li data-proposal-id={item.id} data-proposal-status={item.status}>
                <strong>{item.blockId}</strong>
                <span>{props.host.ui.t(`ui_status_${item.status}`)}</span>
                <Show when={item.resolvedBy}>
                  {(actor) => (
                    <span>
                      {props.host.ui.t('ui_resolved_by', { actor: actor() })}
                    </span>
                  )}
                </Show>
                <div>
                  <For
                    each={computeBlockDiff(
                      item.baseBlockText,
                      item.proposedText
                    )}
                  >
                    {(line) => (
                      <pre data-diff-kind={line.kind}>{line.text}</pre>
                    )}
                  </For>
                </div>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

export function NoteCard(props: ChatCardProps<NoteCardPayload>) {
  const proposal = () => props.result?.proposal;
  return (
    <article
      data-ext-card="rox.shared-notes/note-card"
      data-call-id={props.callId}
    >
      <Show when={proposal()} fallback={<p>{props.host.ui.t('ui_empty')}</p>}>
        {(p) => (
          <>
            <header>
              <strong>{p().blockId}</strong>
              <span data-status={p().status}>
                {props.host.ui.t(`ui_status_${p().status}`)}
              </span>
            </header>
            <div>
              <For each={computeBlockDiff(p().baseBlockText, p().proposedText)}>
                {(line) => <pre data-diff-kind={line.kind}>{line.text}</pre>}
              </For>
            </div>
            <footer>
              <button type="button" data-action="accept">
                {props.host.ui.t('ui_accept')}
              </button>
              <button type="button" data-action="reject">
                {props.host.ui.t('ui_reject')}
              </button>
              <button type="button" data-action="undo">
                {props.host.ui.t('ui_undo')}
              </button>
              <button type="button" data-action="redo">
                {props.host.ui.t('ui_redo')}
              </button>
            </footer>
          </>
        )}
      </Show>
    </article>
  );
}

export function SettingsPage(props: ComponentProps) {
  const requireReview = () =>
    props.host.settings.get<boolean>('agent-edits-require-review');
  const delayMs = () => props.host.settings.get<number>('autosave-delay-ms');
  const maxBytes = () => props.host.settings.get<number>('max-proposal-bytes');

  return (
    <section data-ext-settings="rox.shared-notes">
      <h3>{props.host.ui.t('panel_settings')}</h3>
      <p>
        {props.host.ui.t('setting_agent-edits-require-review_label')}:{' '}
        {String(requireReview())}
      </p>
      <p>
        {props.host.ui.t('setting_autosave-delay-ms_label')}: {delayMs()}
      </p>
      <p>
        {props.host.ui.t('setting_max-proposal-bytes_label')}: {maxBytes()}
      </p>
    </section>
  );
}

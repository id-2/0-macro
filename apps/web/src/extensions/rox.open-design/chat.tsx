// Chat side of `rox.open-design`: the agent shows the template gallery
// (`choose_template`), creates a deck from the pick (`create_deck`), and the
// deck card opens the editor beside the chat once, then on request.

import type {
  AgentToolHandler,
  ChatCardProps,
  Host,
  ObjectRef,
} from '@rox-one/extension-sdk';
import { createSignal, onMount, Show } from 'solid-js';
import { type TemplatePick, TemplateGallery } from './template-gallery';
import { DECK_TEMPLATES, loadTemplateDeck } from './templates';

export const DECK_FILE_TYPE = 'oddeck';

type ChooseInput = { topic: string };
export type ChooseResult = {
  topic: string;
  templates: { id: string; name: string; tagline: string }[];
};
export type TemplateAnswer = { templateId: string; topic: string };

type CreateInput = { templateId: string; title: string };
export type DeckResult = { documentId: string; name: string; templateId: string };

export const toolChooseTemplate: AgentToolHandler<
  ChooseInput,
  ChooseResult
> = async (_host, { input }) => ({
  topic: input.topic,
  templates: DECK_TEMPLATES.map(({ id, name, tagline }) => ({
    id,
    name,
    tagline,
  })),
});

/** Repeating a call returns the deck it made instead of a second one. */
export const toolCreateDeck: AgentToolHandler<
  CreateInput,
  DeckResult
> = async (host, { callId, input }) => {
  const key = `decks/${callId}`;
  const made = (await host.storage.get(key)) as DeckResult | undefined;
  if (made) return made;
  if (!host.documents) throw new Error('documentCreate is not available');
  const html = await loadTemplateDeck(input.templateId);
  if (html === undefined) {
    throw new Error(`unknown template ${input.templateId}`);
  }
  const ref = await host.documents.create({
    name: input.title,
    fileType: DECK_FILE_TYPE,
    bytes: new TextEncoder().encode(html),
  });
  const deck = {
    documentId: ref.id,
    name: ref.title,
    templateId: input.templateId,
  };
  await host.storage.set(key, deck);
  return deck;
};

export function TemplatePickerCard(
  props: ChatCardProps<ChooseResult, TemplateAnswer>
) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const [picked, setPicked] = createSignal<string>();
  const [failed, setFailed] = createSignal(false);
  const pick = async (choice: TemplatePick) => {
    setPicked(choice.name);
    try {
      await props.submit?.({
        templateId: choice.templateId,
        topic: props.result.topic,
      });
    } catch {
      setFailed(true);
    }
  };
  return (
    <div class="flex flex-col gap-2 text-sm" data-testid="open-design-picker">
      <Show
        when={props.submit && !picked()}
        fallback={
          <p role="status">
            {failed()
              ? t('card_pick_failed')
              : picked()
                ? t('card_picked', { name: picked()! })
                : t('card_pick_closed')}
          </p>
        }
      >
        <p>{t('card_pick_prompt', { topic: props.result.topic })}</p>
        <div class="h-96 border border-edge">
          <TemplateGallery t={t} onPick={(choice) => void pick(choice)} />
        </div>
      </Show>
    </div>
  );
}

function deckRef(result: DeckResult): ObjectRef<'document'> {
  return { type: 'document', id: result.documentId, title: result.name };
}

/** Opens the deck beside the session; false when the host could not. */
async function openDeck(
  host: Host,
  result: DeckResult,
  beside: ObjectRef | undefined
): Promise<boolean> {
  if (!beside) return false;
  try {
    await host.ui.openBeside(deckRef(result), beside);
    return true;
  } catch {
    return false;
  }
}

/**
 * The created deck. Rox opens it beside the chat the first time the card
 * shows; once that happened, closing the editor keeps it closed and the card
 * reopens the same document on request.
 */
export function DeckCard(props: ChatCardProps<DeckResult>) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const [failed, setFailed] = createSignal(false);
  const open = async () =>
    setFailed(!(await openDeck(props.host, props.result, props.target)));
  onMount(async () => {
    const key = `opened/${props.result.documentId}`;
    try {
      if (await props.host.storage.get(key)) return;
      await props.host.storage.set(key, true);
    } catch {
      return;
    }
    await openDeck(props.host, props.result, props.target);
  });
  return (
    <div
      class="flex items-center gap-2 text-sm"
      data-testid="open-design-deck-card"
    >
      <span class="truncate font-medium">{props.result.name}</span>
      <Show when={failed()}>
        <span class="text-ink-muted" role="status">
          {t('card_open_failed')}
        </span>
      </Show>
      <button
        type="button"
        class="ml-auto shrink-0 font-medium underline"
        onClick={() => void open()}
      >
        {t('card_open_editor')}
      </button>
    </div>
  );
}

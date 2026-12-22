// Chat side of `rox.open-design`. The agent tools run on the server
// (crates/extensions/extension_packages/src/open_design) and only check their
// input: `choose-template` shows the gallery card, whose pick reaches the
// agent once as the next input; `create-deck` shows the deck card, which
// creates the deck document once per call, opens it beside the chat and
// hands its document id to the agent once as the next input.

import type { ChatCardProps, Host, ObjectRef } from '@rox-one/extension-sdk';
import { createResource, createSignal, Show } from 'solid-js';
import { TemplateGallery, type TemplatePick } from './template-gallery';
import { loadTemplateDeck } from './templates';

export const DECK_FILE_TYPE = 'oddeck';

export type ChooseResult = { topic: string };
export type TemplateAnswer = { templateId: string; topic: string };
export type CreateResult = { templateId: string; title: string };
export type DeckAnswer = { documentId: string };

/** The card data of a tool result: the host may hand `{ text, data }` or the data. */
export function cardData<T>(result: unknown): T {
  return (
    typeof result === 'object' && result !== null && 'data' in result
      ? result.data
      : result
  ) as T;
}

export function TemplatePickerCard(
  props: ChatCardProps<unknown, TemplateAnswer>
) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const topic = () => cardData<ChooseResult>(props.result).topic;
  const [picked, setPicked] = createSignal<string>();
  const [failed, setFailed] = createSignal(false);
  const pick = async (choice: TemplatePick) => {
    setPicked(choice.name);
    try {
      await props.submit?.({ templateId: choice.templateId, topic: topic() });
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
        <p>{t('card_pick_prompt', { topic: topic() })}</p>
        <div class="h-96 border border-edge">
          <TemplateGallery t={t} onPick={(choice) => void pick(choice)} />
        </div>
      </Show>
    </div>
  );
}

type Deck = {
  ref: ObjectRef<'document'>;
  opened: boolean;
  /** The agent got the deck's id. */
  reported?: boolean;
};
/** A stored deck record: a claim while one card creates the deck, then the deck. */
type StoredDeck = Partial<Deck> & { claimedAt?: number };

/** How long a card waits for the deck another card is creating. */
const CLAIM_WAIT_MS = 30_000;
const CLAIM_POLL_MS = 1000;

/**
 * The deck of one `create-deck` call, stored under `key`. The first card to
 * claim the key (the claim's write is revision 1) creates the document; any
 * other showing, in this tab or another, waits for that deck instead of
 * making a second one.
 */
async function deckOf(
  host: Host,
  key: string,
  request: CreateResult
): Promise<Deck> {
  const known = (await host.storage.get<StoredDeck>(key))?.value;
  if (known?.ref)
    return { ...known, ref: known.ref, opened: known.opened === true };
  if (!known) {
    const claim = await host.storage.set(key, { claimedAt: Date.now() });
    if (claim.revision === 1) {
      if (!host.documents) throw new Error('documentCreate is not available');
      const html = await loadTemplateDeck(request.templateId);
      if (html === undefined) throw new Error('unknown template');
      const ref = await host.documents.create({
        name: request.title,
        fileType: DECK_FILE_TYPE,
        bytes: new TextEncoder().encode(html),
      });
      // Unconditional: a later claim by another card (revision 2 and on) only waits.
      await host.storage.set(key, { ref, opened: false });
      return { ref, opened: false };
    }
  }
  for (let waited = 0; waited < CLAIM_WAIT_MS; waited += CLAIM_POLL_MS) {
    await sleep(CLAIM_POLL_MS);
    const stored = (await host.storage.get<StoredDeck>(key))?.value;
    if (stored?.ref)
      return { ...stored, ref: stored.ref, opened: stored.opened === true };
  }
  throw new Error('the deck was not created');
}

const sleep = (ms: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * The created deck. Rox opens it beside the chat the first time; once that
 * happened, closing the editor keeps it closed, and the card reopens the
 * same document on request.
 */
export function DeckCard(props: ChatCardProps<unknown, DeckAnswer>) {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);
  const request = () => cardData<CreateResult>(props.result);
  const [openFailed, setOpenFailed] = createSignal(false);
  const open = async (ref: ObjectRef<'document'>) => {
    if (!props.target) return setOpenFailed(true);
    try {
      await props.host.ui.openBeside(ref, props.target);
      setOpenFailed(false);
    } catch {
      setOpenFailed(true);
    }
  };
  // `taskKey` is unique across chats; `callId` only within one.
  const key = () => `decks/${props.taskKey ?? props.callId}`;
  const [deck] = createResource(async () => {
    try {
      const made = await deckOf(props.host, key(), request());
      if (!made.opened) {
        await props.host.storage.set(key(), { ...made, opened: true });
        await open(made.ref);
      }
      // The agent learns the id once, so it can fill the deck with read-deck
      // and edit-deck; a failed send is tried again when the card shows next.
      if (!made.reported && props.submit) {
        try {
          await props.submit({ documentId: made.ref.id });
          await props.host.storage.set(key(), {
            ...made,
            opened: true,
            reported: true,
          });
        } catch {
          // The deck stays usable; the agent can be told its title.
        }
      }
      return made;
    } catch {
      return null;
    }
  });
  return (
    <div
      class="flex items-center gap-2 text-sm"
      data-testid="open-design-deck-card"
    >
      <span class="truncate font-medium">{request().title}</span>
      <Show when={deck.state === 'ready' && deck() === null}>
        <span class="text-ink-muted" role="status">
          {t('card_create_failed')}
        </span>
      </Show>
      <Show when={openFailed()}>
        <span class="text-ink-muted" role="status">
          {t('card_open_failed')}
        </span>
      </Show>
      <Show when={deck.state === 'ready' && deck()} keyed>
        {(made) => (
          <button
            type="button"
            class="ml-auto shrink-0 font-medium underline"
            onClick={() => void open(made.ref)}
          >
            {t('card_open_editor')}
          </button>
        )}
      </Show>
    </div>
  );
}

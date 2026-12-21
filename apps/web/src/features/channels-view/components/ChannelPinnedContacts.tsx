import { usePreference } from '@app/lib/preferences/use-preference';
import PlusIcon from '@icon/system/regular/plus.svg';
import XIcon from '@icon/system/regular/x.svg';
import { cn } from '@ui';
import { For, Show } from 'solid-js';

export const PINNED_CONTACTS_PREFERENCE_KEY =
  'macro:channels:pinned-contacts:v1';

export type PinnedContact = {
  id: string;
  name: string;
  avatarUrl?: string;
  initials?: string;
  unread?: boolean;
};

export type ChannelPinnedContactsProps = {
  /** Optional controlled list; when omitted, reads from user preference storage. */
  contacts?: readonly PinnedContact[];
  /** Optional candidate contact to quickly pin via the `+` button. */
  onAddClick?: () => void;
  /** Called when a pinned contact avatar is clicked. */
  onSelectContact?: (contact: PinnedContact) => void;
  /** Called after a contact is unpinned. */
  onUnpinContact?: (contactId: string) => void;
  class?: string;
};

function contactInitials(contact: PinnedContact): string {
  if (contact.initials?.trim()) return contact.initials.trim().slice(0, 2);
  const parts = contact.name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0] ?? ''}${parts[1][0] ?? ''}`.toUpperCase();
}

/**
 * Horizontal row of pinned contact avatars displayed above the channel rail filter tabs.
 * Persists user-pinned contacts locally via `usePreference`.
 */
export function ChannelPinnedContacts(props: ChannelPinnedContactsProps) {
  const [savedContacts, setSavedContacts] = usePreference<PinnedContact[]>(
    PINNED_CONTACTS_PREFERENCE_KEY,
    { default: [] }
  );

  const items = () => props.contacts ?? savedContacts();

  const handleUnpin = (contactId: string, event: MouseEvent) => {
    event.stopPropagation();
    if (props.contacts === undefined) {
      setSavedContacts((prev) => prev.filter((item) => item.id !== contactId));
    }
    props.onUnpinContact?.(contactId);
  };

  return (
    <Show when={items().length > 0 || props.onAddClick !== undefined}>
      <div
        role="group"
        aria-label="Закреплённые контакты"
        class={cn(
          'scrollbar-hidden flex w-full items-center gap-2 overflow-x-auto overscroll-x-contain py-1',
          props.class
        )}
      >
        <For each={items()}>
          {(contact) => (
            <div class="group relative flex shrink-0 flex-col items-center gap-1">
              <button
                type="button"
                aria-label={contact.name}
                class="relative flex flex-col items-center gap-1 rounded-xl px-1 py-0.5 outline-none focus-visible:ring-2 focus-visible:ring-accent"
                onClick={() => props.onSelectContact?.(contact)}
              >
                <span class="relative grid size-10 shrink-0 place-items-center overflow-hidden rounded-full bg-surface-2 text-xs font-medium text-ink">
                  <Show
                    when={contact.avatarUrl}
                    fallback={<span>{contactInitials(contact)}</span>}
                  >
                    {(src) => (
                      <img src={src()} alt="" class="size-full object-cover" />
                    )}
                  </Show>
                  <Show when={contact.unread}>
                    <span
                      aria-label="Непрочитанное"
                      class="absolute right-0 bottom-0 size-2.5 rounded-full border-2 border-panel bg-accent"
                    />
                  </Show>
                </span>
                <span class="max-w-12 truncate text-[11px] leading-tight text-ink-muted">
                  {contact.name}
                </span>
              </button>
              <button
                type="button"
                aria-label={`Открепить ${contact.name}`}
                class="absolute -top-0.5 -right-0.5 hidden size-4 items-center justify-center rounded-full bg-surface-2 text-ink-muted hover:text-ink group-hover:flex group-focus-within:flex"
                onClick={(event) => handleUnpin(contact.id, event)}
              >
                <XIcon class="size-2.5" />
              </button>
            </div>
          )}
        </For>
        <Show when={props.onAddClick}>
          {(onAdd) => (
            <button
              type="button"
              aria-label="Закрепить контакт"
              class="flex shrink-0 flex-col items-center gap-1 rounded-xl px-1 py-0.5 text-ink-muted outline-none hover:text-ink focus-visible:ring-2 focus-visible:ring-accent"
              onClick={() => onAdd()()}
            >
              <span class="grid size-10 place-items-center rounded-full border border-dashed border-edge-muted bg-surface-1">
                <PlusIcon class="size-4" />
              </span>
              <span class="text-[11px] leading-tight">Добавить</span>
            </button>
          )}
        </Show>
      </div>
    </Show>
  );
}

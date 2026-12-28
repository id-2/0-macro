import { t } from '@app/lib/i18n';
import PlusIcon from '@phosphor/plus.svg';
import UserIcon from '@phosphor/user.svg';
import UsersThreeIcon from '@phosphor/users-three.svg';
import type { MessengerBotChat } from '@service-storage/generated/schemas/messengerBotChat';
import { Button, Tooltip } from '@ui';
import { For, Show } from 'solid-js';
import { formatActivityDate } from '../../whatsapp-linked/core/chat';

/** What the bot can't do in a chat, when it can't do everything. */
function limitation(chat: MessengerBotChat): string | undefined {
  if (!chat.member) return t('messengerBots.botLeft');
  if (!chat.canPost) return t('messengerBots.botReadOnly');
  return undefined;
}

/** The bot's chats: each is added on its own, or opened once added. */
export function BotChatList(props: {
  label: string;
  chats: readonly MessengerBotChat[];
  /** Remote ids whose add is in flight. */
  adding: ReadonlySet<string>;
  errors: Readonly<Record<string, string>>;
  onAdd: (chat: MessengerBotChat) => void;
  onOpenChat: (chatId: string) => void;
}) {
  return (
    <ul class="flex flex-col" aria-label={props.label}>
      <For each={props.chats}>
        {(chat) => {
          let name: HTMLSpanElement | undefined;
          const busy = () => props.adding.has(chat.remoteId);
          return (
            <li
              class="mx-2 min-w-0 rounded-xl px-2 text-sm not-touch:hover:bg-list-hover focus-within:bg-list-hover"
              data-messenger-chat={chat.kind}
            >
              <div class="flex min-h-9 min-w-0 items-center gap-2 touch:min-h-11">
                <span
                  aria-hidden="true"
                  class="flex size-4 shrink-0 text-ink-muted"
                >
                  <Show
                    when={chat.kind === 'direct'}
                    fallback={<UsersThreeIcon class="size-4" />}
                  >
                    <UserIcon class="size-4" />
                  </Show>
                </span>
                <Tooltip
                  label={chat.name}
                  measureTarget={() => name}
                  as="span"
                  class="flex min-w-0 shrink"
                >
                  <span
                    ref={name}
                    class="ph-no-capture min-w-0 truncate font-medium text-ink"
                  >
                    {chat.name}
                  </span>
                </Tooltip>
                <span class="ml-auto flex shrink-0 items-center gap-2">
                  <time
                    dateTime={chat.lastActivityAt}
                    class="whitespace-nowrap text-xs tabular-nums text-ink-extra-muted @max-md:hidden"
                  >
                    {formatActivityDate(chat.lastActivityAt)}
                  </time>
                  <Show
                    when={chat.chatId}
                    fallback={
                      <Show when={chat.member}>
                        <Button
                          type="button"
                          variant="secondary"
                          size="sm"
                          aria-label={
                            busy()
                              ? t('externalChat.adding')
                              : t('externalChat.addNamed', { name: chat.name })
                          }
                          disabled={busy()}
                          onClick={() => props.onAdd(chat)}
                        >
                          <PlusIcon class="size-3.5" />
                          <span class="@max-md:hidden">
                            {busy()
                              ? t('externalChat.adding')
                              : t('externalChat.add')}
                          </span>
                        </Button>
                      </Show>
                    }
                  >
                    {(chatId) => (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        aria-label={t('messengerBots.openNamed', {
                          name: chat.name,
                        })}
                        onClick={() => props.onOpenChat(chatId())}
                      >
                        {t('externalChat.open')}
                      </Button>
                    )}
                  </Show>
                </span>
              </div>
              <Show when={limitation(chat)}>
                {(note) => (
                  <p class="pb-2 pl-6 text-xs text-ink-muted">{note()}</p>
                )}
              </Show>
              <Show when={props.errors[chat.remoteId]}>
                {(error) => (
                  <p role="alert" class="pb-2 pl-6 text-xs text-failure-ink">
                    {error()}
                  </p>
                )}
              </Show>
            </li>
          );
        }}
      </For>
    </ul>
  );
}

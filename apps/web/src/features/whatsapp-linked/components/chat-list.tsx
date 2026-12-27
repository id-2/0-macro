import { t } from '@app/lib/i18n';
import MegaphoneIcon from '@phosphor/megaphone-simple.svg';
import PlusIcon from '@phosphor/plus.svg';
import UserIcon from '@phosphor/user.svg';
import UsersThreeIcon from '@phosphor/users-three.svg';
import { Button, cn, Tooltip } from '@ui';
import { createSignal, For, type JSX, Match, Show, Switch } from 'solid-js';
import {
  cannotAddLabel,
  chatMetadata,
  communityTitle,
  formatActivityDate,
  nameInCommunity,
  type WhatsAppChat,
} from '../core/chat';
import { ConversationSection } from './conversation-sections';

/**
 * One line per chat, like Macro's other lists: icon, name, muted kind and
 * last activity. `actions` show on hover or focus (always on touch); `status`
 * stays visible.
 */
function ChatRow(props: {
  chat: WhatsAppChat;
  /** Under its community's heading a group goes by its own name. */
  inCommunity?: boolean;
  actions?: JSX.Element;
  status?: string;
  error?: string;
  /** Keep the actions visible, e.g. while an add is in flight. */
  pinActions?: boolean;
}) {
  const name = () =>
    props.inCommunity
      ? nameInCommunity(props.chat)
      : communityTitle(props.chat.name, props.chat.community);
  return (
    <div
      class="group/chat mx-2 min-w-0 rounded-xl px-2 text-sm not-touch:hover:bg-list-hover focus-within:bg-list-hover"
      data-whatsapp-chat={props.chat.jid}
      data-whatsapp-chat-kind={props.chat.kind}
    >
      <div class="flex min-h-9 min-w-0 items-center gap-2 touch:min-h-11">
        <span aria-hidden="true" class="flex size-4 shrink-0 text-ink-muted">
          <Switch fallback={<UsersThreeIcon class="size-4" />}>
            <Match when={props.chat.kind === 'direct'}>
              <UserIcon class="size-4" />
            </Match>
            <Match when={props.chat.community?.announcements}>
              <MegaphoneIcon class="size-4" />
            </Match>
          </Switch>
        </span>
        <Tooltip label={name()} as="span" class="flex min-w-0 shrink">
          <span class="ph-no-capture min-w-0 truncate font-medium text-ink">
            {name()}
          </span>
        </Tooltip>
        <span
          class={cn(
            'min-w-0 shrink-[2] truncate text-xs text-ink-extra-muted',
            // A narrow pane keeps the room for the name.
            props.status && '@max-md:hidden'
          )}
        >
          {chatMetadata(props.chat)}
        </span>
        <span class="ml-auto flex min-w-0 shrink-[9999] items-center gap-2">
          <Show when={props.status}>
            <span class="truncate text-xs text-ink-extra-muted">
              {props.status}
            </span>
          </Show>
          <Show when={props.actions}>
            <span
              class={cn(
                'flex shrink-0 items-center gap-1 opacity-0 not-touch:group-hover/chat:opacity-100 group-focus-within/chat:opacity-100 touch:opacity-100',
                (props.pinActions || props.error) && 'opacity-100'
              )}
            >
              {props.actions}
            </span>
          </Show>
          <Show when={props.chat.lastActivityAt}>
            {(at) => (
              <time
                dateTime={at()}
                class="shrink-0 whitespace-nowrap text-right text-xs tabular-nums text-ink-extra-muted @max-md:hidden touch:hidden"
              >
                {formatActivityDate(at())}
              </time>
            )}
          </Show>
        </span>
      </div>
      {/* On its own line, whole: it says what to do next. */}
      <Show when={props.error}>
        <p role="alert" class="pb-2 pl-6 text-xs text-failure-ink">
          {props.error}
        </p>
      </Show>
    </div>
  );
}

/**
 * One section's chats: ones to add with one click, ones someone shared with
 * the viewer, and (while searching) the viewer's own added ones, each with
 * the action that fits.
 */
export function ChatList(props: {
  label: string;
  chats: WhatsAppChat[];
  inCommunity?: boolean;
  /** JIDs whose add is in flight. */
  adding: ReadonlySet<string>;
  errors: Readonly<Record<string, string>>;
  onAdd: (chat: WhatsAppChat) => void;
  onOpenChat: (chatId: string) => void;
}) {
  return (
    <ul class="flex flex-col" aria-label={props.label}>
      <For each={props.chats}>
        {(chat) => {
          const shared = () =>
            chat.inMacro?.kind === 'shared' ? chat.inMacro : undefined;
          const sharedBy = () => {
            const by = shared();
            return by && t('externalChat.sharedBy', { owner: by.ownerName });
          };
          const own = () =>
            chat.inMacro?.kind === 'own' ? chat.inMacro : undefined;
          return (
            <li>
              <ChatRow
                chat={chat}
                inCommunity={props.inCommunity}
                error={props.errors[chat.jid]}
                pinActions={props.adding.has(chat.jid)}
                status={sharedBy()}
                actions={
                  <Switch
                    fallback={
                      <Button
                        type="button"
                        variant="secondary"
                        size="sm"
                        aria-label={
                          props.adding.has(chat.jid)
                            ? t('externalChat.adding')
                            : t('externalChat.addNamed', { name: chat.name })
                        }
                        disabled={props.adding.has(chat.jid)}
                        onClick={() => props.onAdd(chat)}
                      >
                        <PlusIcon class="size-3.5" />
                        {/* Phones keep every row's action visible, and a narrow pane
                            needs the room for the name, so just the + there. */}
                        <span class="@max-md:hidden mobile:hidden">
                          {props.adding.has(chat.jid)
                            ? t('externalChat.adding')
                            : t('externalChat.add')}
                        </span>
                      </Button>
                    }
                  >
                    <Match when={own()}>
                      {(mine) => (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          onClick={() => props.onOpenChat(mine().chatId)}
                        >
                          {t('externalChat.open')}
                        </Button>
                      )}
                    </Match>
                    <Match when={shared()}>
                      {(by) => (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          aria-label={t('externalChat.openShared', {
                            name: chat.name,
                            owner: by().ownerName,
                          })}
                          onClick={() => props.onOpenChat(by().chatId)}
                        >
                          {t('externalChat.open')}
                        </Button>
                      )}
                    </Match>
                  </Switch>
                }
              />
            </li>
          );
        }}
      </For>
    </ul>
  );
}

/** Chats Macro can't hold yet, folded away with the reason for each. */
export function UnsupportedChatList(props: {
  chats: WhatsAppChat[];
  /** Searching unfolds the list so matches show. */
  forceOpen: boolean;
}) {
  const [open, setOpen] = createSignal(false);
  return (
    <div class="px-2 pt-3">
      <ConversationSection
        title={t('externalChat.cannotAddCount', {
          count: props.chats.length,
        })}
        open={open() || props.forceOpen}
        onOpenChange={setOpen}
      >
        <ul class="flex flex-col" aria-label={t('externalChat.cannotAddTitle')}>
          <For each={props.chats}>
            {(chat) => (
              <li>
                <ChatRow chat={chat} status={cannotAddLabel(chat)} />
              </li>
            )}
          </For>
        </ul>
      </ConversationSection>
    </div>
  );
}

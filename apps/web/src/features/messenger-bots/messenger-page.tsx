import { SearchBar } from '@app/components/view-shell';
import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import {
  ConnectionFactList,
  IntegrationDetailsDialog,
} from '@app/features/settings/connections/integration-details';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import DotsThreeIcon from '@phosphor/dots-three.svg';
import InfoIcon from '@phosphor/info.svg';
import LinkBreakIcon from '@phosphor/link-break.svg';
import WarningIcon from '@phosphor/warning.svg';
import { queryReadyGate } from '@queries/gate';
import {
  useAddMessengerBotChatMutation,
  useConnectMessengerBotMutation,
  useDisconnectMessengerBotMutation,
  useMessengerBotChatsQuery,
  useMessengerBotsQuery,
} from '@queries/messenger-bots';
import { traceLoad } from '@queries/whatsapp-linked/operation';
import type { MessengerBotAccount } from '@service-storage/generated/schemas/messengerBotAccount';
import type { MessengerBotChat } from '@service-storage/generated/schemas/messengerBotChat';
import type { MessengerBotDescriptor } from '@service-storage/generated/schemas/messengerBotDescriptor';
import { Button, ConfirmDialog, Dropdown } from '@ui';
import { createSignal, type JSX, Match, Show, Switch } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { formatRelativeTimestamp } from '../entity/utils/timestamp';
import { chatProvider } from '../external-chat/providers';
import { BotChatList } from './components/bot-chat-list';
import { ConnectBot } from './components/connect-form';
import {
  accountProblem,
  addFailure,
  botFacts,
  chatGroups,
  connectFailure,
  disconnectFact,
  emptyChats,
  failureCode,
  type Messenger,
  messengerStatus,
} from './core/messenger';

function Failure(props: { message: string; onRetry: () => void }) {
  return (
    <div class="flex flex-wrap items-center gap-3 px-4 py-4 text-sm text-ink-muted">
      <span role="alert">{props.message}</span>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        onClick={props.onRetry}
      >
        {t('common.tryAgain')}
      </Button>
    </div>
  );
}

/** Something the owner has to know about a connected bot. */
function Notice(props: { children: JSX.Element }) {
  return (
    <div
      role="status"
      class="mx-4 mt-3 flex items-start gap-2 rounded-xl border border-edge-muted px-4 py-3 text-sm leading-5 text-ink"
    >
      <WarningIcon
        aria-hidden="true"
        class="mt-0.5 size-4 shrink-0 text-ink-muted"
      />
      <p class="min-w-0">{props.children}</p>
    </div>
  );
}

/** The connected bot: who it is, when it last synced, and its menu. */
function BotStrip(props: {
  provider: Messenger;
  account: MessengerBotAccount;
  pending: boolean;
  onAbout: (opener: HTMLElement) => void;
  onDisconnect: () => void;
}) {
  let options!: HTMLButtonElement;
  const service = () => chatProvider(props.provider);
  const synced = () => props.account.lastSyncedAt;
  return (
    <div class="flex min-w-0 flex-1 items-center gap-3 text-sm">
      <span
        aria-hidden="true"
        class={`flex size-8 shrink-0 items-center justify-center rounded-lg ${service().badgeClass}`}
      >
        <Dynamic component={service().icon} class="size-4" />
      </span>
      <div class="flex min-w-0 flex-1 flex-col">
        <span class="ph-no-capture break-words font-medium text-ink">
          {props.account.name}
          <Show when={props.account.username}>
            {(username) => (
              <span class="font-normal text-ink-muted"> @{username()}</span>
            )}
          </Show>
        </span>
        <span class="text-xs text-ink-muted" data-messenger-status>
          {t('externalChat.connected')}
          {' · '}
          <Show when={synced()} fallback={t('messengerBots.neverSynced')}>
            {(at) =>
              t('messengerBots.synced', {
                time: formatRelativeTimestamp(at()),
              })
            }
          </Show>
        </span>
      </div>
      <Dropdown placement="bottom-end">
        <Dropdown.Trigger
          ref={options}
          variant="ghost"
          size="icon-sm"
          class="shrink-0 text-ink-muted hover:text-ink"
          aria-label={t('messengerBots.options', {
            provider: service().label,
          })}
          disabled={props.pending}
        >
          <DotsThreeIcon class="size-4" />
        </Dropdown.Trigger>
        <Dropdown.Content class="min-w-52">
          <Dropdown.Group>
            <Dropdown.Item onSelect={() => props.onAbout(options)}>
              <InfoIcon class="size-4" />
              {t('externalChat.about')}
            </Dropdown.Item>
            <Dropdown.Item
              class="text-failure data-highlighted:bg-failure-bg"
              onSelect={props.onDisconnect}
            >
              <LinkBreakIcon class="size-4" />
              {t('externalChat.disconnect')}
            </Dropdown.Item>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
    </div>
  );
}

/** Ending a connection, asked with its consequences first. */
function createDisconnect(props: {
  provider: Messenger;
  account: MessengerBotAccount;
}) {
  const disconnect = useDisconnectMessengerBotMutation();
  const [confirming, setConfirming] = createSignal(false);
  const label = () => chatProvider(props.provider).label;
  const end = async () => {
    const name = label();
    try {
      await disconnect.mutateAsync({
        provider: props.provider,
        generation: props.account.generation,
      });
      toast.success(t('messengerBots.disconnected', { provider: name }));
    } catch {
      toast.failure(t('messengerBots.disconnectFailed', { provider: name }));
    } finally {
      setConfirming(false);
    }
  };
  return {
    pending: () => disconnect.isPending,
    ask: () => setConfirming(true),
    Confirm: () => (
      <ConfirmDialog
        open={confirming()}
        onOpenChange={setConfirming}
        title={t('messengerBots.disconnectTitle', { provider: label() })}
        body={
          <ConnectionFactList
            facts={[
              {
                id: 'disconnect',
                text: disconnectFact(props.provider, label()),
              },
            ]}
          />
        }
        confirmLabel={t('externalChat.disconnect')}
        cancelLabel={t('common.cancel')}
        tone="danger"
        pending={disconnect.isPending}
        onConfirm={end}
      />
    ),
  };
}

/** The bot of a messenger that was turned off: its access can be deleted. */
function LeftoverBot(props: {
  provider: Messenger;
  account: MessengerBotAccount;
}) {
  const ending = createDisconnect(props);
  return (
    <div class="mt-2 flex flex-col items-start gap-2">
      <p class="ph-no-capture text-ink">
        {t('messengerBots.offConnected', { name: props.account.name })}
      </p>
      <Button
        type="button"
        size="sm"
        variant="secondary"
        disabled={ending.pending()}
        onClick={ending.ask}
      >
        {t('externalChat.disconnect')}
      </Button>
      <ending.Confirm />
    </div>
  );
}

/** A connected bot's page: its state, and the chats to add one by one. */
function ConnectedBot(props: {
  provider: Messenger;
  descriptor: MessengerBotDescriptor;
  account: MessengerBotAccount;
  onOpenChat: (chatId: string) => void;
}) {
  const user = useUserId();
  const service = () => chatProvider(props.provider);
  const label = () => service().label;
  const chats = useMessengerBotChatsQuery(
    () => user() ?? '',
    () => props.provider,
    () => true
  );
  const list = () => (queryReadyGate(chats) ? chats.data : undefined);
  const add = useAddMessengerBotChatMutation();
  const [query, setQuery] = createSignal('');
  const [adding, setAdding] = createSignal<ReadonlySet<string>>(new Set());
  const [errors, setErrors] = createSignal<Record<string, string>>({});
  const [aboutOpener, setAboutOpener] = createSignal<HTMLElement>();
  const [aboutOpen, setAboutOpen] = createSignal(false);
  const ending = createDisconnect(props);

  const addChat = async (chat: MessengerBotChat) => {
    if (adding().has(chat.remoteId)) return;
    setErrors(({ [chat.remoteId]: _previous, ...rest }) => rest);
    setAdding((current) => new Set(current).add(chat.remoteId));
    try {
      await add.mutateAsync({
        provider: props.provider,
        remoteId: chat.remoteId,
        kind: chat.kind,
      });
    } catch (error) {
      setErrors((current) => ({
        ...current,
        [chat.remoteId]: addFailure(failureCode(error)),
      }));
    } finally {
      setAdding((current) => {
        const next = new Set(current);
        next.delete(chat.remoteId);
        return next;
      });
    }
  };

  const facts = () => botFacts(props.descriptor, props.provider, label());

  return (
    <>
      <div class="flex flex-col gap-3 px-4 pt-4">
        <BotStrip
          provider={props.provider}
          account={props.account}
          pending={ending.pending()}
          onAbout={(opener) => {
            setAboutOpener(opener);
            setAboutOpen(true);
          }}
          onDisconnect={ending.ask}
        />
        <SearchBar
          label={t('messengerBots.search', { provider: label() })}
          placeholder={t('messengerBots.searchPlaceholder')}
          value={query()}
          onValueChange={setQuery}
          class="w-full max-w-md"
        />
      </div>
      <Show when={accountProblem(props.account, label())}>
        {(problem) => <Notice>{problem()}</Notice>}
      </Show>
      <Show when={props.account.readsAllMessages === false}>
        <Notice>
          {props.provider === 'telegram'
            ? t('messengerBots.privacyMode')
            : t('messengerBots.partialReading')}
        </Notice>
      </Show>
      <Switch>
        <Match when={list()}>
          {(all) => {
            const groups = () => chatGroups(all(), query());
            const section = (title: string, chats: MessengerBotChat[]) => (
              <Show when={chats.length}>
                <section aria-label={title} class="flex flex-col gap-1">
                  <h2 class="px-4 text-xs font-semibold tracking-tight text-ink-extra-muted">
                    {title}
                  </h2>
                  <BotChatList
                    label={title}
                    chats={chats}
                    adding={adding()}
                    errors={errors()}
                    onAdd={(chat) =>
                      fireAndForget(addChat(chat), 'messenger-bots.add')
                    }
                    onOpenChat={props.onOpenChat}
                  />
                </section>
              </Show>
            );
            return (
              <div class="flex flex-col gap-4 pt-4">
                <Show when={all().length > 0 && all().every((c) => !c.chatId)}>
                  <p
                    class="px-4 text-sm leading-5 text-ink-muted"
                    role="status"
                  >
                    {t('messengerBots.noneChosen')}
                  </p>
                </Show>
                {section(t('externalChat.directMessages'), groups().direct)}
                {section(t('externalChat.groups'), groups().groups)}
                <Show when={!groups().direct.length && !groups().groups.length}>
                  <p class="max-w-2xl px-4 text-sm leading-5 text-ink-muted">
                    {query().trim()
                      ? t('messengerBots.noMatches')
                      : emptyChats(props.provider, label())}
                  </p>
                </Show>
              </div>
            );
          }}
        </Match>
        <Match when={chats.isPending}>
          <ViewSkeleton.Rows
            label={t('externalChat.loadingChats')}
            class="px-2 pt-3"
          />
        </Match>
        <Match when={chats.isError}>
          <Failure
            message={t('externalChat.chatsLoadFailed')}
            onRetry={() => fireAndForget(chats.refetch(), 'messenger-bots')}
          />
        </Match>
      </Switch>
      <IntegrationDetailsDialog
        open={aboutOpen()}
        onOpenChange={setAboutOpen}
        opener={aboutOpener()}
        icon={<Dynamic component={service().icon} class="text-ink" />}
        name={label()}
        meta={<span class="ph-no-capture">{props.account.name}</span>}
        description={t('messengerBots.aboutBody', { provider: label() })}
        facts={facts()}
        categories={[]}
      />
      <ending.Confirm />
    </>
  );
}

/**
 * One messenger in External: connect a bot of your own, then add the chats it
 * is in, one by one.
 */
export function MessengerPage(props: {
  provider: Messenger;
  onOpenChat: (chatId: string) => void;
}) {
  const user = useUserId();
  const label = () => chatProvider(props.provider).label;
  const bots = useMessengerBotsQuery(() => user() ?? '');
  const connect = useConnectMessengerBotMutation();
  const status = () =>
    messengerStatus(props.provider, {
      isPending: bots.isPending,
      data: queryReadyGate(bots) ? bots.data : undefined,
    });
  traceLoad('messenger_bot.page.load', () => {
    const { kind } = status();
    if (kind === 'checking') return;
    return {
      outcome: kind === 'unknown' ? 'error' : 'success',
      attrs: {
        'messenger_bot.provider': props.provider,
        'messenger_bot.status': kind,
      },
    };
  });
  const kind = <Kind extends ReturnType<typeof status>['kind']>(
    wanted: Kind
  ) => {
    const current = status();
    return current.kind === wanted
      ? (current as Extract<ReturnType<typeof status>, { kind: Kind }>)
      : undefined;
  };

  return (
    <div class="@container flex min-w-0 flex-col pb-4">
      <Switch>
        <Match when={kind('checking')}>
          <ViewSkeleton.Rows
            label={t('externalChat.sideChecking')}
            count={2}
            class="px-2 py-3"
          />
        </Match>
        <Match when={kind('unknown')}>
          <Failure
            message={t('messengerBots.unknown', { provider: label() })}
            onRetry={() => fireAndForget(bots.refetch(), 'messenger-bots')}
          />
        </Match>
        <Match when={kind('off')}>
          {(current) => (
            <div class="flex max-w-2xl flex-col gap-1 px-5 py-4 text-sm leading-5">
              <h2 class="font-semibold text-ink">
                {t('messengerBots.offTitle', { provider: label() })}
              </h2>
              <p class="text-ink-muted">
                {t('messengerBots.offBody', { provider: label() })}
              </p>
              <Show when={current().account}>
                {(account) => (
                  <LeftoverBot provider={props.provider} account={account()} />
                )}
              </Show>
            </div>
          )}
        </Match>
        <Match when={kind('not-connected')}>
          {(current) => (
            <div class="px-4 py-4">
              <ConnectBot
                provider={props.provider}
                descriptor={current().descriptor}
                signedOut={current().signedOut}
                onConnect={async (fields) => {
                  try {
                    await connect.mutateAsync({
                      provider: props.provider,
                      fields,
                    });
                    return undefined;
                  } catch (error) {
                    return connectFailure(
                      failureCode(error),
                      props.provider,
                      label()
                    );
                  }
                }}
              />
            </div>
          )}
        </Match>
        <Match when={kind('connected')}>
          {(current) => (
            <ConnectedBot
              provider={props.provider}
              descriptor={current().descriptor}
              account={current().account}
              onOpenChat={props.onOpenChat}
            />
          )}
        </Match>
      </Switch>
    </div>
  );
}

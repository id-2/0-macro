import { SearchBar } from '@app/components/view-shell';
import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { connectionFacts } from '@app/features/settings/connections/connection-facts';
import { IntegrationDetailsDialog } from '@app/features/settings/connections/integration-details';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { isMobile } from '@core/mobile/isMobile';
import { fireAndForget } from '@core/util/fireAndForget';
import NotePencilIcon from '@phosphor/note-pencil.svg';
import WhatsappIcon from '@phosphor/whatsapp-logo.svg';
import { Button, ConfirmDialog } from '@ui';
import { createSignal, Match, onMount, Show, Switch } from 'solid-js';
import { match } from 'ts-pattern';
import { AccountStrip, ConnectCard } from '../components/account-card';
import { ChatList, UnsupportedChatList } from '../components/chat-list';
import {
  ConversationSection,
  ConversationSectionList,
} from '../components/conversation-sections';
import { NewChatDialog } from '../components/new-chat-dialog';
import { PairingDialog, type PasskeyMode } from '../components/pairing-dialog';
import { useWhatsAppLinked } from '../context/whatsapp-linked-context';
import { accountStatus } from '../core/account';
import { addFailureMessage } from '../core/add';
import {
  chatSections,
  conversationSections,
  noneChosen,
  type WhatsAppChat,
} from '../core/chat';
import { createPairingFlow } from '../primitives/pairing-flow';

/** The Contacts section's id for its remembered open state. */
const CONTACTS_SECTION = 'contacts';

function Notice(props: { children: string }) {
  return (
    <p role="alert" class="text-sm text-ink-muted">
      {props.children}
    </p>
  );
}

function LoadFailure(props: { message: string; onRetry: () => void }) {
  return (
    <div class="flex items-center gap-3 px-4 py-2 text-sm text-ink-muted">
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

/** Connected, and nothing is synced yet: what choosing a chat does. */
function NoneChosen() {
  return (
    <div
      role="status"
      class="mx-4 mt-3 flex flex-col gap-1 rounded-xl border border-edge-muted px-4 py-3 text-sm"
    >
      <p class="font-medium text-ink">{t('externalChat.noneChosenTitle')}</p>
      <p class="leading-5 text-ink-muted">{t('externalChat.noneChosenBody')}</p>
    </div>
  );
}

/**
 * The External tab's WhatsApp page: link an account, then add its chats from
 * WhatsApp's chat list, newest activity first.
 */
export function WhatsAppPage(props: {
  /** A pairing to show at once, handed off by id from another device. */
  resumePairingId?: string;
}) {
  const whatsapp = useWhatsAppLinked();
  const status = () =>
    whatsapp.account.data === undefined
      ? undefined
      : accountStatus(whatsapp.account.data);
  const linked = () => {
    const current = status();
    return current?.kind === 'connected' ? current : undefined;
  };
  const unlinked = () => {
    const current = status();
    return current?.kind === 'not-connected' ? current : undefined;
  };
  const connected = () => linked() !== undefined;
  const chats = whatsapp.chats(connected);
  const [query, setQuery] = createSignal('');
  const pairing = createPairingFlow(connected, whatsapp);
  // A pairing handed off from a browser opens here in Macro desktop.
  onMount(() => {
    if (props.resumePairingId) pairing.resume(props.resumePairingId);
  });
  const passkeyMode = (): PasskeyMode => {
    const capability = whatsapp.passkey;
    const pairingId = pairing.pairingId();
    return match(capability)
      .with({ kind: 'native' }, () => ({ kind: 'native' as const }))
      .with({ kind: 'handoff' }, ({ desktopUrl }) =>
        pairingId
          ? { kind: 'handoff' as const, desktopUrl: desktopUrl(pairingId) }
          : { kind: 'unsupported' as const }
      )
      .with({ kind: 'unsupported' }, () => ({ kind: 'unsupported' as const }))
      .exhaustive();
  };
  const [confirmingDisconnect, setConfirmingDisconnect] = createSignal(false);
  const [aboutOpener, setAboutOpener] = createSignal<HTMLElement>();
  const [aboutOpen, setAboutOpen] = createSignal(false);
  const [startingChat, setStartingChat] = createSignal(false);
  const [adding, setAdding] = createSignal<ReadonlySet<string>>(new Set());
  const [addErrors, setAddErrors] = createSignal<Record<string, string>>({});

  const disconnect = async (generation: number) => {
    const result = await whatsapp.disconnect(generation);
    setConfirmingDisconnect(false);
    if (result.isErr()) {
      toast.failure(t('externalChat.disconnectFailed'));
      return;
    }
    // WhatsApp unlinks the device asynchronously; its Linked devices list is
    // the authority either way.
    toast.success(
      result.value.remoteUnlinkRequested
        ? t('externalChat.disconnected')
        : t('externalChat.disconnectedLocally')
    );
  };

  const setPending = (jid: string, pending: boolean) =>
    setAdding((current) => {
      const next = new Set(current);
      if (pending) next.add(jid);
      else next.delete(jid);
      return next;
    });
  const add = async (chat: WhatsAppChat) => {
    if (adding().has(chat.jid)) return;
    setAddErrors(({ [chat.jid]: _previous, ...rest }) => rest);
    setPending(chat.jid, true);
    const result = await whatsapp.add(chat);
    setPending(chat.jid, false);
    if (result.isErr())
      setAddErrors((current) => ({
        ...current,
        [chat.jid]: addFailureMessage(result.error),
      }));
  };

  return (
    <div class="@container flex min-w-0 flex-col">
      <Switch>
        <Match when={whatsapp.account.isPending}>
          <ViewSkeleton.Rows
            label={t('externalChat.loadingAccount')}
            count={2}
            class="px-2 py-3"
          />
        </Match>
        <Match when={!status()}>
          <LoadFailure
            message={t('externalChat.accountLoadFailed')}
            onRetry={whatsapp.account.refetch}
          />
        </Match>
        <Match when={linked()}>
          {(current) => (
            <>
              <div class="sticky top-0 z-10 flex flex-col gap-2 bg-panel px-4 pt-4 pb-1 touch:static">
                <div class="flex min-w-0 flex-wrap items-center gap-3 touch:flex-col-reverse touch:flex-nowrap touch:items-stretch">
                  <div class="flex min-w-64 max-w-md flex-1 items-center gap-2 touch:min-w-0 touch:max-w-none">
                    <SearchBar
                      label={t('externalChat.search')}
                      placeholder={t('externalChat.searchPlaceholder')}
                      value={query()}
                      onValueChange={setQuery}
                      class="min-w-0 flex-1"
                    />
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      aria-label={t('externalChat.newChat')}
                      onClick={() => setStartingChat(true)}
                    >
                      <NotePencilIcon class="size-3.5" />
                      <span class="@max-md:hidden mobile:hidden">
                        {t('externalChat.newChat')}
                      </span>
                    </Button>
                  </div>
                  <div class="ml-auto min-w-0 touch:ml-0">
                    <AccountStrip
                      account={current().account}
                      pending={
                        whatsapp.isDisconnecting() || whatsapp.isConnecting()
                      }
                      onAbout={(opener) => {
                        setAboutOpener(opener);
                        setAboutOpen(true);
                      }}
                      onDisconnect={() => setConfirmingDisconnect(true)}
                    />
                  </div>
                </div>
              </div>
              <Switch>
                <Match when={chats.data}>
                  {(list) => {
                    const sections = () => chatSections(list(), query());
                    const searching = () => query().trim() !== '';
                    const kinds = () => conversationSections(sections().listed);
                    return (
                      <>
                        <Show when={noneChosen(list()) && !searching()}>
                          <NoneChosen />
                        </Show>
                        {/* External's sidebar (or the phone's drill-in list)
                            already lists added chats; here only search hits. */}
                        <div class="flex flex-col gap-(--sidebar-section-gap) px-2 pt-3">
                          <ConversationSectionList
                            sections={kinds()}
                            // A search shows its matches in every section.
                            isOpen={(id) =>
                              searching() || whatsapp.sections.isOpen(id)
                            }
                            onOpenChange={whatsapp.sections.setOpen}
                            list={(items, label) => (
                              <ChatList
                                label={label}
                                chats={items}
                                inCommunity={items[0]?.community !== undefined}
                                adding={adding()}
                                errors={addErrors()}
                                onAdd={(chat) =>
                                  fireAndForget(
                                    add(chat),
                                    'whatsapp-linked.add'
                                  )
                                }
                                onOpenChat={whatsapp.openChat}
                              />
                            )}
                          />
                        </div>
                        <Show when={sections().contacts.length}>
                          <div class="px-2 pt-(--sidebar-section-gap)">
                            <ConversationSection
                              title={t('externalChat.contacts')}
                              open={
                                searching() ||
                                whatsapp.sections.isOpen(CONTACTS_SECTION)
                              }
                              onOpenChange={(open) =>
                                whatsapp.sections.setOpen(
                                  CONTACTS_SECTION,
                                  open
                                )
                              }
                            >
                              <ChatList
                                label={t('externalChat.contacts')}
                                chats={sections().contacts}
                                adding={adding()}
                                errors={addErrors()}
                                onAdd={(chat) =>
                                  fireAndForget(
                                    add(chat),
                                    'whatsapp-linked.add'
                                  )
                                }
                                onOpenChat={whatsapp.openChat}
                              />
                            </ConversationSection>
                          </div>
                        </Show>
                        <Show
                          when={
                            !sections().listed.length &&
                            !sections().contacts.length
                          }
                        >
                          <p class="px-4 py-2 text-sm text-ink-extra-muted">
                            {searching()
                              ? t('externalChat.noMatches')
                              : list().length
                                ? t('externalChat.allAdded')
                                : t('externalChat.noChatsAtAll')}
                          </p>
                        </Show>
                        <Show when={sections().unsupported.length}>
                          <UnsupportedChatList
                            chats={sections().unsupported}
                            forceOpen={searching()}
                          />
                        </Show>
                      </>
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
                  <LoadFailure
                    message={t('externalChat.chatsLoadFailed')}
                    onRetry={chats.refetch}
                  />
                </Match>
              </Switch>
              <IntegrationDetailsDialog
                open={aboutOpen()}
                onOpenChange={setAboutOpen}
                opener={aboutOpener()}
                icon={<WhatsappIcon class="text-ink" />}
                name="WhatsApp"
                meta={
                  <>
                    <span>{t('externalChat.connected')}</span>
                    <Show when={current().account.phone}>
                      {(phone) => <span class="ph-no-capture">{phone()}</span>}
                    </Show>
                  </>
                }
                description={t('externalChat.aboutDescription')}
                facts={connectionFacts({ kind: 'whatsapp' })}
                categories={[]}
              />
              <NewChatDialog
                open={startingChat()}
                onOpenChange={setStartingChat}
                onStart={(phoneNumber) =>
                  whatsapp
                    .startChat(phoneNumber)
                    .map(({ chatId }) => whatsapp.openChat(chatId))
                }
              />
              <ConfirmDialog
                open={confirmingDisconnect()}
                onOpenChange={setConfirmingDisconnect}
                title={t('externalChat.disconnectTitle')}
                body={t('externalChat.disconnectBody')}
                confirmLabel={t('externalChat.disconnect')}
                cancelLabel={t('common.cancel')}
                tone="danger"
                pending={whatsapp.isDisconnecting()}
                onConfirm={() => disconnect(current().account.generation)}
              />
            </>
          )}
        </Match>
        <Match when={unlinked()}>
          {(current) => (
            <div class="flex flex-col gap-3 px-4 py-4">
              <ConnectCard
                reconnect={current().reconnect}
                phone={isMobile()}
                pending={whatsapp.isConnecting()}
                onConnect={() => pairing.start()}
              />
              <Show when={pairing.startFailed() && !pairing.open()}>
                <Notice>{t('externalChat.startFailed')}</Notice>
              </Show>
            </div>
          )}
        </Match>
      </Switch>
      <PairingDialog
        open={pairing.open()}
        step={pairing.step()}
        refreshing={pairing.refreshing()}
        retryFailed={pairing.startFailed()}
        passkey={passkeyMode()}
        ceremony={pairing.passkey()}
        onConfirmPasskey={() =>
          fireAndForget(pairing.confirmPasskey(), 'whatsapp-linked.passkey')
        }
        onHandOff={pairing.handOff}
        onRetry={pairing.retry}
        onCancel={pairing.cancel}
      />
    </div>
  );
}

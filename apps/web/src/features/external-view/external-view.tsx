import { ViewShell, ViewSidebar } from '@app/components/view-shell';
import { TutorialSidebarItem } from '@app/features/video-tutorials';
import { t } from '@app/lib/i18n';
import { SplitRouter, useNavigate, useParams } from '@app/lib/split-router';
import {
  externalBotRoute,
  externalChatRoute,
  externalRoute,
} from '@app/routes/routes';
import { useSplitDisplayName } from '@components/app/split-layout/layoutUtils';
import { SplitPanel } from '@components/app/split-panel';
import { useUserId } from '@core/context/user';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import { useExternalChatsQuery } from '@queries/external-chats';
import { useExternalChatListsSync } from '@queries/external-chats/sync';
import { queryReadyGate } from '@queries/gate';
import { useMessengerBotsQuery } from '@queries/messenger-bots';
import { useWhatsappLinkedAccountQuery } from '@queries/whatsapp-linked';
import { traceLoad } from '@queries/whatsapp-linked/operation';
import { ExternalChatProvider } from '@service-storage/generated/schemas/externalChatProvider';
import { useSearchParams } from '@solidjs/router';
import { Button } from '@ui';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { z } from 'zod';
import { providerIdentity } from '../external-chat/providers/identity';
import { externalChatApi } from '../external-chat/queries/production-api';
import {
  messengerStatus,
  sidebarState,
} from '../messenger-bots/core/messenger';
import { createOpenSections } from '../whatsapp-linked/primitives/open-sections';
import { decodeAccount } from '../whatsapp-linked/queries/decode';
import { WhatsAppLinked } from '../whatsapp-linked/whatsapp-linked';
import { InMacroChats, UnreadCount } from './components/in-rox-section';
import { connectionState } from './core/connection-state';
import { ExternalPage } from './external-page';
import { ExternalPageHeader } from './views/mobile/external-page-header';

type Provider = ExternalChatProvider;

/**
 * External: accounts on outside messaging apps that bring conversations into
 * Macro, one sidebar entry per provider. Chats in Macro open in the main pane
 * at `/external/chat/:chatId`; on touch the list drills into the chat.
 * WhatsApp's account page is the default; a messenger reached through a bot
 * has its own at `/external/bot/:messenger`, listed while this Rox has it on
 * or while chats added from it can be read.
 */
export function ExternalView() {
  useSplitDisplayName(() => t('externalChat.externalTitle'));
  // Read once: the pairing id is consumed, then dropped from the URL.
  const [search, setSearch] = useSearchParams();
  const handedOffPairing = z.uuid().safeParse(search.whatsappPairing).data;
  if (search.whatsappPairing !== undefined)
    setSearch({ whatsappPairing: undefined }, { replace: true });

  useExternalChatListsSync();
  const userId = useUserId();
  const chats = useExternalChatsQuery(externalChatApi, () => userId() ?? '');
  const inMacro = () => (queryReadyGate(chats) ? chats.data : undefined);
  const providerChats = (provider: Provider) =>
    inMacro()?.filter((chat) => chat.provider === provider);
  traceLoad('external_chat.list.load', () => {
    if (chats.isError) return { outcome: 'error' };
    const list = inMacro();
    if (!list) return;
    return {
      outcome: 'success',
      attrs: {
        'external_chat.count': list.length,
        'external_chat.unread': list.filter((chat) => chat.unreadCount).length,
      },
    };
  });

  const whatsappAccount = useWhatsappLinkedAccountQuery(() => userId() ?? '');
  const bots = useMessengerBotsQuery(() => userId() ?? '');
  const botsRead = () => ({
    isPending: bots.isPending,
    data: queryReadyGate(bots) ? bots.data : undefined,
  });
  const connection = (provider: Provider) =>
    provider === 'whatsapp'
      ? connectionState({
          isPending: whatsappAccount.isPending,
          account: queryReadyGate(whatsappAccount)
            ? decodeAccount(whatsappAccount.data.account)
            : undefined,
        })
      : sidebarState(messengerStatus(provider, botsRead()));
  /**
   * WhatsApp, the messengers that are on, and any with chats to read or a bot
   * left to disconnect.
   */
  const providers = createMemo(
    () =>
      Object.values(ExternalChatProvider).filter(
        (provider) =>
          provider === 'whatsapp' ||
          botsRead().data?.messengers.some((on) => on.provider === provider) ||
          botsRead().data?.accounts.some(
            (bot) => bot.provider === provider && bot.state === 'connected'
          ) ||
          !!providerChats(provider)?.length
      ),
    undefined,
    { equals: (a, b) => a.join() === b.join() }
  );
  // Touch has no provider headings, so one without chats has nothing to say.
  const touchProviders = () =>
    providers().filter(
      (provider) => provider === 'whatsapp' || !!providerChats(provider)?.length
    );

  const params = useParams<{ chatId?: string; messenger?: string }>();
  const navigate = useNavigate();
  const openChat = (chatId: string) =>
    fireAndForget(
      navigate({ route: externalChatRoute, params: { chatId } }),
      'external-view'
    );
  const openProvider = (provider: Provider) =>
    fireAndForget(
      provider === 'whatsapp'
        ? navigate({ route: externalRoute, params: {} })
        : navigate({
            route: externalBotRoute,
            params: { messenger: provider },
          }),
      'external-view'
    );
  const isOpenPage = (provider: Provider) =>
    !params.chatId && (params.messenger ?? 'whatsapp') === provider;
  const [folded, setFolded] = createSignal<Provider[]>([]);
  const toggleFolded = (provider: Provider) =>
    setFolded((current) =>
      current.includes(provider)
        ? current.filter((item) => item !== provider)
        : [...current, provider]
    );
  // Folding one provider's groups leaves the others' as they were.
  const sections = new Map(
    Object.values(ExternalChatProvider).map((provider) => [
      provider,
      createOpenSections(`macro:${provider}:sidebar-sections:v2`, userId),
    ])
  );
  const inMacroChats = (provider: Provider) => (
    <InMacroChats
      label={providerIdentity(provider).label}
      connection={connection(provider)}
      chats={providerChats(provider)}
      isPending={chats.isPending}
      isError={chats.isError}
      activeChatId={params.chatId}
      isOpen={(id) => sections.get(provider)?.isOpen(id) ?? true}
      onOpenChange={(id, open) => sections.get(provider)?.setOpen(id, open)}
      onOpenChat={openChat}
      onRetry={() => fireAndForget(chats.refetch(), 'external-view')}
    />
  );
  const unread = (provider: Provider) =>
    (providerChats(provider) ?? []).reduce(
      (sum, chat) => sum + chat.unreadCount,
      0
    );

  const whatsappPage = () => (
    <ExternalPage
      title="WhatsApp"
      mobileHeader={
        isTouchDevice() ? <ExternalPageHeader title="WhatsApp" /> : undefined
      }
    >
      {/* Above the chats, so people who haven't linked WhatsApp see it too.
            Its rows are sidebar-style items, so the entry is one, inset to
            line up with the chats below it. Touch devices show no tutorial. */}
      <div class="px-4 pt-2 empty:hidden">
        <TutorialSidebarItem tutorial="whatsapp" />
      </div>
      {/* Touch has no sidebar: the chats in Macro lead the page. */}
      <Show when={isTouchDevice()}>
        <section aria-labelledby="external-chats" class="px-2">
          <h2
            id="external-chats"
            class="px-2 pt-4 pb-1 text-xs font-semibold tracking-tight text-ink-extra-muted"
          >
            {t('externalChat.inRox')}
          </h2>
          <For each={touchProviders()}>
            {(provider) => inMacroChats(provider)}
          </For>
        </section>
      </Show>
      <WhatsAppLinked resumePairingId={handedOffPairing} />
    </ExternalPage>
  );

  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <ViewShell.Root
          asidePreferenceKey="external"
          aside={{ preserveDuringResize: false }}
          resizable
        >
          <ViewShell.Aside>
            <ViewSidebar.Root
              reorderId="external"
              aria-label={t('externalChat.sidebarLabel')}
            >
              <ViewSidebar.Header>
                <div class="flex min-w-0 items-center gap-1">
                  <ViewSidebar.CloseButton class="shrink-0" />
                  <ViewSidebar.Title>
                    {t('externalChat.externalTitle')}
                  </ViewSidebar.Title>
                </div>
              </ViewSidebar.Header>
              <ViewSidebar.Content>
                <For each={providers()}>
                  {(provider) => {
                    const open = () => !folded().includes(provider);
                    return (
                      <ViewSidebar.Section
                        id={`provider:${provider}`}
                        label={providerIdentity(provider).label}
                        headerless
                      >
                        <ViewSidebar.Nav
                          aria-label={providerIdentity(provider).label}
                        >
                          <ViewSidebar.TreeItem
                            active={isOpenPage(provider)}
                            label={providerIdentity(provider).label}
                            expanded={open()}
                            onToggle={() => toggleFolded(provider)}
                            onClick={() => openProvider(provider)}
                          >
                            <ViewSidebar.Icon>
                              <Dynamic
                                component={providerIdentity(provider).icon}
                              />
                            </ViewSidebar.Icon>
                            <span class="min-w-0 flex-1 truncate">
                              {providerIdentity(provider).label}
                            </span>
                            <Show when={!open()}>
                              <UnreadCount count={unread(provider)} />
                            </Show>
                          </ViewSidebar.TreeItem>
                          <ViewSidebar.Branch open={open()}>
                            {inMacroChats(provider)}
                          </ViewSidebar.Branch>
                        </ViewSidebar.Nav>
                      </ViewSidebar.Section>
                    );
                  }}
                </For>
                {/* Unknown is said, never shown as "no other messengers". */}
                <Show when={bots.isError && !botsRead().data}>
                  <div class="flex flex-wrap items-center gap-2 px-(--sidebar-item-inset) py-1.5 text-sm text-ink-muted">
                    <span role="alert">{t('messengerBots.listUnknown')}</span>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() =>
                        fireAndForget(bots.refetch(), 'external-view')
                      }
                    >
                      {t('common.tryAgain')}
                    </Button>
                  </div>
                </Show>
              </ViewSidebar.Content>
            </ViewSidebar.Root>
          </ViewShell.Aside>
          <ViewShell.Main>
            <Show when={isTouchDevice()}>
              <ViewShell.Header class="empty:hidden">
                <ViewSidebar.Toggle action="expand" presentation="pill" />
              </ViewShell.Header>
            </Show>
            <SplitRouter.Outlet fallback={whatsappPage} />
          </ViewShell.Main>
        </ViewShell.Root>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
}

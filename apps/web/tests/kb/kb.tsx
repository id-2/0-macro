import '@app/lib/analytics';
import '@app/index.css';
import {
  buildKbOpenPath,
  copyKbUriToClipboard,
  useKbCommandItems,
} from '@app/features/command/kb-items';
import type { KbInitialParams } from '@app/features/kb/context/KbContext';
import { KbView } from '@app/features/kb/views/KbView';
import { interfaceLanguageReady, setInterfaceLanguage, t } from '@app/lib/i18n';
import { FloatRegionHost } from '@components/app/mobile/float-regions/FloatRegionHost';
import { ToastRegion } from '@core/component/Toast/ToastRegion';
import { UserContextProvider } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { parseInternalAppLink } from '@core/util/roxAppUrl';
import { authKeys } from '@queries/auth/keys';
import type { UserInfoData } from '@queries/auth/user-info';
import { queryClient } from '@queries/client';
import { storageServiceClient } from '@service-storage/client';
import { MemoryRouter, Route } from '@solidjs/router';
import { QueryClientProvider } from '@tanstack/solid-query';
import {
  createSignal,
  For,
  Match,
  onCleanup,
  onMount,
  Show,
  Switch,
} from 'solid-js';
import { render } from 'solid-js/web';
import { createFakeKbApi, FIXTURE_USER_ID } from './fake-kb-api';

function KbCmdKHarness(props: { onNavigatePath: (path: string) => void }) {
  const [open, setOpen] = createSignal(false);
  const [query, setQuery] = createSignal('');
  const { items } = useKbCommandItems(query, open);

  onMount(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setOpen((prev) => !prev);
      } else if (event.key === 'Escape' && open()) {
        setOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    onCleanup(() => window.removeEventListener('keydown', onKeyDown));
  });

  return (
    <>
      <button
        type="button"
        data-testid="kb-cmdk-trigger"
        onClick={() => setOpen(true)}
        class="fixed bottom-3 right-3 z-40 rounded-md border border-edge-subtle bg-surface-raised px-2.5 py-1 text-xs font-medium text-ink shadow-sm"
      >
        Cmd+K
      </button>

      <Show when={open()}>
        <div
          class="fixed inset-0 z-50 flex items-start justify-center bg-surface/80 pt-20 backdrop-blur-xs"
          data-testid="kb-cmdk-modal"
        >
          <div class="w-full max-w-lg rounded-lg border border-edge-subtle bg-surface p-3 shadow-lg">
            <input
              type="search"
              data-testid="kb-cmdk-input"
              value={query()}
              onInput={(e) => setQuery(e.currentTarget.value)}
              placeholder={t('commandMenu.searchPlaceholder')}
              class="w-full rounded-md border border-edge-subtle bg-surface-muted px-3 py-2 text-sm text-ink outline-none"
            />
            <div class="mt-2 flex max-h-72 flex-col gap-1 overflow-y-auto">
              <For each={items()}>
                {(item) => (
                  <Switch>
                    <Match when={item.kind === 'kb-uri' ? item : false}>
                      {(uriItem) => (
                        <button
                          type="button"
                          data-testid={`kb-cmdk-uri-${uriItem().rejected ? 'rejected' : 'valid'}`}
                          onClick={() => {
                            if (!uriItem().rejected) {
                              props.onNavigatePath(
                                buildKbOpenPath({
                                  recordId: uriItem().recordId,
                                })
                              );
                              setOpen(false);
                            }
                          }}
                          class="flex items-center justify-between rounded-md px-2.5 py-2 text-left text-xs hover:bg-surface-hover"
                        >
                          <span class="truncate text-ink">
                            {uriItem().rejected
                              ? t('commandMenu.kbUnsupportedItemLink')
                              : t('commandMenu.kbOpenItemLink', {
                                  uri: uriItem().uri,
                                })}
                          </span>
                          <span class="rounded bg-surface-muted px-1.5 py-0.5 text-[10px]">
                            {t('commandMenu.kbBadge')}
                          </span>
                        </button>
                      )}
                    </Match>
                    <Match when={item.kind === 'kb-record' ? item : false}>
                      {(kbItem) => (
                        <div
                          class="flex items-center justify-between gap-2 rounded-md px-2.5 py-2 text-xs hover:bg-surface-hover"
                          data-testid={`kb-cmdk-row-${kbItem().recordId}`}
                        >
                          <button
                            type="button"
                            class="flex min-w-0 flex-1 items-center gap-2 text-left"
                            onClick={() => {
                              props.onNavigatePath(
                                buildKbOpenPath({ recordId: kbItem().recordId })
                              );
                              setOpen(false);
                            }}
                          >
                            <span class="truncate font-medium text-ink">
                              {kbItem().name}
                            </span>
                            <Show when={kbItem().groupName}>
                              {(grp) => (
                                <span class="truncate text-ink-muted">
                                  {grp()}
                                </span>
                              )}
                            </Show>
                            <span class="tabular-nums text-ink-extra-muted">
                              {kbItem().rank.toFixed(2)}
                            </span>
                          </button>
                          <div class="flex shrink-0 items-center gap-1">
                            <Show when={kbItem().groupId}>
                              <button
                                type="button"
                                data-testid={`cmdk-kb-reveal-${kbItem().recordId}`}
                                onClick={() => {
                                  props.onNavigatePath(
                                    buildKbOpenPath({
                                      recordId: kbItem().recordId,
                                      groupId: kbItem().groupId,
                                      revealGroup: true,
                                    })
                                  );
                                  setOpen(false);
                                }}
                                class="rounded border border-edge-subtle px-2 py-0.5 text-[11px] text-ink"
                              >
                                {t('commandMenu.kbRevealInGroup')}
                              </button>
                            </Show>
                            <button
                              type="button"
                              data-testid={`cmdk-kb-copy-${kbItem().recordId}`}
                              onClick={() => {
                                document.body.dataset.copied = kbItem().uri;
                                fireAndForget(
                                  copyKbUriToClipboard(kbItem().uri),
                                  'kb'
                                );
                              }}
                              class="rounded border border-edge-subtle px-2 py-0.5 text-[11px] text-ink"
                            >
                              {t('commandMenu.kbCopyItemLink')}
                            </button>
                          </div>
                        </div>
                      )}
                    </Match>
                  </Switch>
                )}
              </For>
            </div>
          </div>
        </div>
      </Show>
    </>
  );
}

async function bootFixture() {
  try {
    await bootFixtureInner();
  } catch (err) {
    console.error('[kb-fixture-boot]', err);
    throw err;
  }
}

async function bootFixtureInner() {
  const root = document.getElementById('root');
  if (!root) throw new Error('Missing fixture root');

  const boards = new URLSearchParams(window.location.search).has('boards')
    ? await import('./boards')
    : undefined;
  Object.assign(
    storageServiceClient.kb,
    createFakeKbApi({ quoteCard: !!boards })
  );

  // Record clipboard writes reliably in headless Chromium without failing on non-configurable globals.
  try {
    const clipboardProto = Object.getPrototypeOf(navigator.clipboard) as {
      writeText?: (text: string) => Promise<void>;
    } | null;
    const origWrite = clipboardProto?.writeText?.bind(navigator.clipboard);
    if (clipboardProto) {
      clipboardProto.writeText = async (value: string) => {
        document.body.dataset.copied = value;
        if (origWrite) {
          try {
            await origWrite(value);
          } catch {
            // Headless fixture ignores browser clipboard permission errors after recording dataset.copied.
          }
        }
      };
    }
  } catch {
    // Fallback handled by Playwright clipboard permissions / direct dataset.copied updates.
  }

  const fixtureUser: UserInfoData = {
    id: FIXTURE_USER_ID,
    permissions: [],
    email: 'kb-tester@rox.one',
    name: 'KB Tester',
    licenseStatus: 'active',
    tutorialComplete: true,
    isAgent: false,
    group: null,
    hasChromeExt: false,
    authenticated: true,
    userId: FIXTURE_USER_ID,
    hasTrialed: false,
    aiDataConsent: false,
    referralCode: '',
    createdAt: null,
    handle: undefined,
  };
  queryClient.setQueryData(authKeys.userInfo.queryKey, fixtureUser);

  const search = new URLSearchParams(window.location.search);
  const lang = search.get('lang') === 'ru' ? 'ru' : 'en';
  setInterfaceLanguage(lang);
  await interfaceLanguageReady(5_000);

  const [viewMount, setViewMount] = createSignal<{
    key: number;
    initial: KbInitialParams;
  }>({
    key: 1,
    initial: {
      recordId: search.get('record') ?? undefined,
      databaseId: search.get('database') ?? undefined,
      groupId: search.get('group') ?? undefined,
      smartGroupId: search.get('smartGroup') ?? undefined,
    },
  });

  const navigatePath = (rawPath: string) => {
    const target = parseInternalAppLink(rawPath) ?? {
      path: rawPath.split('?')[0] ?? '/kb',
      query: rawPath.includes('?') ? rawPath.split('?')[1] : undefined,
    };
    const nextParams = new URLSearchParams(target.query ?? '');
    setViewMount((prev) => ({
      key: prev.key + 1,
      initial: {
        recordId: nextParams.get('record') ?? undefined,
        databaseId: nextParams.get('database') ?? undefined,
        groupId: nextParams.get('group') ?? undefined,
        smartGroupId: nextParams.get('smartGroup') ?? undefined,
      },
    }));
  };

  // The inspector navigates to source documents, so it needs a router.
  const Fixture = () => (
    <QueryClientProvider client={queryClient}>
      <UserContextProvider>
        <div class="relative flex h-dvh w-screen overflow-hidden bg-surface text-ink">
          <div class="h-full min-w-0 flex-1">
            <Show when={viewMount()} keyed>
              {(state) => (
                <KbView
                  initial={state.initial}
                  documentActions={
                    boards && {
                      open: ({ id }) => {
                        document.body.dataset.opened = id;
                      },
                      addToBoard: boards.addToTargetBoard,
                    }
                  }
                />
              )}
            </Show>
          </div>
          <Show when={boards}>{(fixture) => fixture().BoardsFixture()}</Show>
          <KbCmdKHarness onNavigatePath={navigatePath} />
          <FloatRegionHost />
          <ToastRegion />
        </div>
      </UserContextProvider>
    </QueryClientProvider>
  );

  render(
    () => (
      <MemoryRouter>
        <Route path="/" component={Fixture} />
      </MemoryRouter>
    ),
    root
  );
}

fireAndForget(bootFixture(), 'kb');

import { createComposerSourceGroups } from '@app/lib/extension-host/views/composer-sources';
import { t } from '@app/lib/i18n';
import {
  ComposerAddDrawer,
  ComposerAddMenu,
  type ComposerAddMenuGroup,
} from '@channel/Input/ComposerAddMenu';
import type { ExtensionMentionItem } from '@core/component/LexicalMarkdown/utils/mentionsUtils';
import { ConnectedAppIcon } from '@core/connectors/ConnectedAppIcon';
import { useSettingsState } from '@core/constant/SettingsState';
import { useSettingsTabAvailable } from '@core/constant/settingsTabsConfig';
import { isMobile } from '@core/mobile/isMobile';
import { createControlFocusScopes } from '@core/util/create-control-focus-scopes';
import { lazy } from '@core/util/lazy';
import LightningIcon from '@icon/system/regular/lightning.svg';
import PlugsIcon from '@icon/system/regular/plugs.svg';
import PlusIcon from '@icon/system/regular/plus.svg';
import BooksIcon from '@phosphor/books.svg';
import { Button, Dialog } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { createSignal, Show, Suspense } from 'solid-js';
import { match } from 'ts-pattern';
import type {
  CapabilityStatus,
  ProviderId,
} from '../../settings/connections/model';
import { providerIcon } from '../../settings/connections/provider-meta';
import { useConnectionsModel } from '../../settings/connections/use-connections-model';
import { agentAttachmentItems } from './attachment-menu';

const IntegrationsView = lazy(async () => ({
  default: (await import('../../settings/connections/integrations-view'))
    .IntegrationsView,
}));
const LeftoverRow = lazy(async () => ({
  default: (await import('../../settings/connections/leftover-row'))
    .LeftoverRow,
}));

type Target =
  | { kind: 'overview' }
  | { kind: 'provider'; provider: ProviderId; title: string }
  | { kind: 'other'; connectionId: string; title: string };

function connectionDescription(
  status: CapabilityStatus,
  account?: string
): string {
  return match(status)
    .with('connected', () => account || t('agentSession.openConnection'))
    .with('off', () => t('agentSession.connectionOff'))
    .with('action-required', 'not-connected', () =>
      t('agentSession.connectionAttention')
    )
    .exhaustive();
}

/** Shared composer actions plus the owner's existing connection settings. */
export function AgentComposerAddMenu(props: {
  openFiles: () => void;
  openImages: () => void;
  imageUnsupportedReason?: string;
  openLibrary: () => void;
  openSkills: () => void;
  getEditor: () => HTMLElement | null | undefined;
  session?: boolean;
  disabled?: boolean;
  onOpenChange?: (open: boolean) => void;
  onFocusScopeChange?: (active: boolean) => void;
  /** Inserts a package's "+" row into the composer; without it none are listed. */
  insertPackageRow?: (item: ExtensionMentionItem) => void;
}) {
  const setFocusScope = createControlFocusScopes<'menu' | 'drawer' | 'target'>(
    (active) => props.onFocusScopeChange?.(active)
  );
  const connections = useConnectionsModel();
  const settings = useSettingsState();
  const isTabAvailable = useSettingsTabAvailable();
  const [drawerOpen, updateDrawerOpen] = createSignal(false);
  const [menuOpen, setMenuOpen] = createSignal(false);
  // Packages are asked only while the + is open.
  const packageSources = createComposerSourceGroups({
    role: 'plus',
    query: () => '',
    open: () => !!props.insertPackageRow && (menuOpen() || drawerOpen()),
  });
  const packageGroups = (): ComposerAddMenuGroup[] =>
    packageSources.groups().flatMap((group): ComposerAddMenuGroup[] => {
      const insert = props.insertPackageRow;
      if (!insert || group.status === 'loading') return [];
      if (group.status === 'failed') {
        return [
          {
            label: group.title,
            items: [
              {
                id: `${group.key}#retry`,
                label: t('extensionHost.composerSourceFailed', {
                  name: group.title,
                }),
                icon: <PlugsIcon />,
                onSelect: () => packageSources.retry(group.key),
              },
            ],
          },
        ];
      }
      return [
        {
          label: group.title,
          items: group.rows.map((row) => ({
            id: `${group.key}#${row.id}`,
            label: row.label,
            description: row.detail,
            icon: <PlugsIcon />,
            focusesEditor: true,
            onSelect: () =>
              insert({
                kind: 'extension',
                id: `${group.key}#${row.id}`,
                data: {
                  sourceKey: group.key,
                  label: row.label,
                  detail: row.detail,
                  insert: row.insert,
                },
              }),
          })),
        },
      ];
    });
  const [target, updateTarget] = createSignal<Target>();
  const setDrawerOpen = (open: boolean) => {
    if (open) setFocusScope('drawer', true);
    updateDrawerOpen(open);
    props.onOpenChange?.(open || !!target());
  };
  const setTarget = (next: Target | undefined) => {
    if (next) {
      setFocusScope('target', true);
      // The new dialog takes focus ownership; a superseded drawer can skip
      // its final-focus callback when another trap opens during its exit.
      if (!drawerOpen()) setFocusScope('drawer', false);
      setFocusScope('menu', false);
    }
    updateTarget(next);
    props.onOpenChange?.(drawerOpen() || !!next);
  };
  const openTarget = (next: Target) => {
    // Release the mobile add sheet before opening the next focus trap.
    if (isMobile()) queueMicrotask(() => setTarget(next));
    else setTarget(next);
  };
  const groups = (): ComposerAddMenuGroup[] => [
    {
      items: [
        ...agentAttachmentItems(
          props.openFiles,
          props.openImages,
          props.imageUnsupportedReason
        ),
        {
          id: 'library',
          label: t('agentSession.addLibrary'),
          description: t('agentSession.addLibraryHint'),
          icon: <BooksIcon />,
          hint: '@',
          onSelect: props.openLibrary,
          focusesEditor: true,
        },
        {
          id: 'skills',
          label: props.session
            ? t('agentSession.skillsCommands')
            : t('agentSession.useSkill'),
          description: t('agentSession.browseSkills'),
          icon: <LightningIcon />,
          hint: '/',
          onSelect: props.openSkills,
          focusesEditor: true,
        },
      ],
    },
    {
      label: t('agentSession.connections'),
      items: [
        ...connections.model().capabilities.map((connection) => ({
          id: connection.id,
          label: connection.title,
          description: connectionDescription(
            connection.status,
            connection.account !== connection.title
              ? connection.account
              : undefined
          ),
          icon: providerIcon(connection.provider),
          onSelect: () =>
            openTarget({
              kind: 'provider',
              provider: connection.provider,
              title: connection.title,
            }),
        })),
        ...connections.model().leftovers.map((connection) => ({
          id: connection.id,
          label: connection.title,
          description: connectionDescription(connection.status),
          icon:
            connection.kind === 'app' ? (
              <ConnectedAppIcon appSlug={connection.appSlug} />
            ) : (
              <PlugsIcon />
            ),
          onSelect: () =>
            openTarget({
              kind: 'other',
              connectionId: connection.id,
              title: connection.title,
            }),
        })),
        ...(!connections.ready()
          ? [
              {
                id: 'loading',
                label: t('agentSession.loadingConnections'),
                icon: <PlugsIcon />,
                disabled: true,
                onSelect: () => {},
              },
            ]
          : []),
        ...(connections.error()
          ? [
              {
                id: 'retry',
                label: t('agentSession.retryConnections'),
                description: t('agentSession.connectionsFailed'),
                icon: <PlugsIcon />,
                onSelect: connections.retry,
              },
            ]
          : []),
        {
          id: 'connect',
          label: t('agentSession.addConnections'),
          description: t('agentSession.addConnectionsHint'),
          icon: <PlusIcon />,
          onSelect: () => openTarget({ kind: 'overview' }),
        },
        {
          id: 'manage',
          label: t('agentSession.manageConnections'),
          description: t('agentSession.manageConnectionsHint'),
          icon: <PlugsIcon />,
          onSelect: () => openTarget({ kind: 'overview' }),
        },
      ],
    },
    ...packageGroups(),
  ];
  return (
    <>
      <ComposerAddMenu
        groups={groups()}
        disabled={props.disabled}
        onOpenDrawer={() => setDrawerOpen(true)}
        onFocusScopeChange={(active) => {
          setMenuOpen(active);
          setFocusScope('menu', active);
        }}
        placement="bottom-start"
        contentClass="w-[min(42rem,calc(100vw-2rem))] max-h-[min(32rem,var(--kb-popper-content-available-height))] overflow-y-auto"
      />
      <ComposerAddDrawer
        groups={groups()}
        getEditor={props.getEditor}
        open={drawerOpen()}
        onOpenChange={setDrawerOpen}
        onCloseFocus={() => {
          if (!drawerOpen()) setFocusScope('drawer', false);
        }}
      />
      <Show when={target()} keyed>
        {(selected) => (
          <Dialog
            open
            onOpenChange={(open) => {
              if (!open) setTarget(undefined);
            }}
            onCloseAutoFocus={() =>
              queueMicrotask(() => {
                if (!target()) setFocusScope('target', false);
              })
            }
            position="center"
            visibleScrim
            class="w-[min(46rem,calc(100vw-2rem))] max-h-[85dvh] overflow-y-auto rounded-2xl bg-panel"
          >
            <div class="flex items-center justify-between gap-3 border-b border-edge-muted px-5 py-3">
              <Dialog.Title class="text-base font-medium">
                {selected.kind === 'overview'
                  ? t('agentSession.connections')
                  : selected.title}
              </Dialog.Title>
              <Dialog.CloseButton as={Button} variant="ghost" size="sm">
                {t('agentSession.done')}
              </Dialog.CloseButton>
            </div>
            <Suspense
              fallback={
                <Skeleton.List
                  label={t('agentSession.loadingConnection')}
                  variant="entity"
                  count={5}
                  class="p-5"
                />
              }
            >
              <Show
                when={selected.kind === 'other' ? selected : undefined}
                fallback={
                  <IntegrationsView
                    initialProvider={
                      selected.kind === 'provider'
                        ? selected.provider
                        : undefined
                    }
                    onOpenLocalAgents={
                      isTabAvailable('Harness')
                        ? () => {
                            setTarget(undefined);
                            settings.openSettings('Harness');
                          }
                        : undefined
                    }
                    onOpenMacroMcp={() => {
                      setTarget(undefined);
                      settings.openSettings('Agent');
                    }}
                    onOpenEmailSettings={() => {
                      setTarget(undefined);
                      settings.openSettings('Email');
                    }}
                  />
                }
              >
                {(other) => (
                  <div class="p-5">
                    <Show
                      when={connections
                        .model()
                        .leftovers.find(
                          (connection) => connection.id === other().connectionId
                        )}
                      fallback={
                        <p class="text-sm text-ink-muted">
                          {t('agentSession.connectionGone')}
                        </p>
                      }
                    >
                      {(connection) => <LeftoverRow leftover={connection()} />}
                    </Show>
                  </div>
                )}
              </Show>
            </Suspense>
          </Dialog>
        )}
      </Show>
    </>
  );
}

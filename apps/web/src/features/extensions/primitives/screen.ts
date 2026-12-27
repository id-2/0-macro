import { fireAndForget } from '@core/util/fireAndForget';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
} from 'solid-js';
import { match } from 'ts-pattern';
import type { ExtensionsCapabilities } from '../context/extensions-context';
import {
  changeForAction,
  type ExtensionCardModel,
  type PermissionRow,
  type ProfileComposition,
  permissionRows,
  profileComposition,
  toCardModel,
} from '../core/card-model';
import type { PrimaryAction, SecondaryAction } from '../core/card-state';
import type { EditorialCollectionId } from '../core/collections';
import type {
  DetailSection,
  ExtensionsSearch,
  ExtensionsTab,
} from '../core/route';
import type {
  ActiveTheme,
  ContributionToggle,
  ExtensionDetails,
  ExtensionFailure,
  ExtensionPack,
  ExtensionProfile,
  LocalizedText,
  SlotHolderEntry,
} from '../core/types';
import { type BotStore, createBotStore } from './bots';
import { type BrowseState, createBrowse } from './browse';
import { type ChangeFlow, createChangeFlow } from './change-flow';
import {
  createProfileSelection,
  type ProfileSelection,
} from './profile-selection';
import { createRevoke, type RevokeFlow } from './revoke';

export type ChangeVersions = {
  from: string;
  to: string;
  changes?: LocalizedText;
};

/** A pack with the state of each member in the managed profile. */
export type PackView = {
  id: string;
  name: string;
  description: string;
  items: { id: string; name: string; installed: boolean }[];
  /** False until the profile's extensions are known; nothing is offered before. */
  known: boolean;
  /** The member the next install plans; none when all are installed. */
  next?: { id: string; name: string };
};

/** Where the surface is: route params and its search namespace, as accessors. */
export type ExtensionsLocation = {
  tab: Accessor<ExtensionsTab>;
  packageId: Accessor<string | undefined>;
  search: Accessor<ExtensionsSearch>;
};

/** What the host does for the surface; navigation stays the host's policy. */
export type ExtensionsHost = {
  go(tab: ExtensionsTab, packageId?: string): void;
  setSearch(patch: Partial<ExtensionsSearch>): void;
  /** Runs the package's first action (its manifest `firstRun`). */
  openFirstRun(packageId: string): void;
  /** Opens the app's connection flow for a required connection. */
  openConnections(packageId: string): void;
  /** Opens the profile of one of the person's bots. */
  openBot(botId: string, tab?: 'settings'): void;
  /** Opens the person's own chat with one of their bots. */
  openBotChat(botId: string): void;
  /** Says that a bot was created, with its tag when it is known. */
  announceBot(name: string, handle: string | undefined): void;
  /** Reloads the client so a pending release activates. */
  restart(): void;
  /** True when the local tab host suspended the package after reaching its crash budget. */
  isSuspended?(packageId: string): boolean;
  /** Clears local runtime suspension and reactivates the package in this tab. */
  resume?(packageId: string): void;
};

export type DetailView =
  | { t: 'none' }
  | { t: 'loading' }
  | { t: 'error'; failure: ExtensionFailure }
  | {
      t: 'ready';
      details: ExtensionDetails;
      card: ExtensionCardModel;
      permissions: PermissionRow[];
      /** Refetch failed; the earlier card stays. */
      failure?: ExtensionFailure;
    };

export type ExtensionsScreen = {
  location: ExtensionsLocation;
  guideEnabled: Accessor<boolean>;
  language: Accessor<string>;
  profile: ProfileSelection;
  bots: BotStore;
  openBot: ExtensionsHost['openBot'];
  openBotChat: ExtensionsHost['openBotChat'];
  browse: BrowseState;
  detail: Accessor<DetailView>;
  change: ChangeFlow;
  revoke: RevokeFlow;
  checking: Accessor<boolean>;
  /** Name of the package the change dialog is about. */
  changeName: Accessor<string>;
  /** Versions an update or rollback goes between, and what the publisher says changed. */
  changeVersions: Accessor<ChangeVersions | undefined>;
  selectedProfile: Accessor<ExtensionProfile | undefined>;
  setTab(tab: ExtensionsTab): void;
  setQuery(query: string): void;
  collection: Accessor<EditorialCollectionId | undefined>;
  setCollection(collection: EditorialCollectionId | undefined): void;
  openPackage(packageId: string): void;
  back(): void;
  showSection(section: DetailSection): void;
  runPrimary(card: ExtensionCardModel): void;
  runSecondary(card: ExtensionCardModel, action: SecondaryAction): void;
  recheck(packageId: string): Promise<void>;
  isSuspended(packageId: string): boolean;
  resume(packageId: string): void;
  /** The on/off switch of an installed package plans enable or disable. */
  setEnabled(packageId: string, enabled: boolean): void;
  slotHolders: Accessor<SlotHolderEntry[]>;
  busySlotKey: Accessor<string | undefined>;
  setSlotHolder(slotId: string, qualifier: string, choice: string): void;
  /** What the managed profile's extensions are doing; unknown while filtered. */
  composition: Accessor<ProfileComposition | undefined>;
  packs: Accessor<PackView[]>;
  busyPackId: Accessor<string | undefined>;
  installPack(packId: string): void;
  activeTheme: Accessor<ActiveTheme | null>;
  busyTheme: Accessor<boolean>;
  setActiveTheme(input: {
    packageId: string | null;
    themeId: string | null;
    tokens: Record<string, string>;
  }): void;
  contributionToggles: Accessor<ContributionToggle[]>;
  busyContributionId: Accessor<string | undefined>;
  setContributionToggle(contributionId: string, disabled: boolean): void;
};

/**
 * The surface's shared state, created once above the desktop/mobile switch.
 * Views read it and call its actions; they hold layout state only.
 */
export function createExtensionsScreen(
  capabilities: ExtensionsCapabilities,
  requestedLocation: ExtensionsLocation,
  host: ExtensionsHost,
  guideEnabled: Accessor<boolean>
): ExtensionsScreen {
  const location = {
    ...requestedLocation,
    tab: createMemo(() => {
      const tab = requestedLocation.tab();
      return tab === 'guide' && !guideEnabled() ? 'browse' : tab;
    }),
  };
  const { source, language, device } = capabilities;
  const profile = createProfileSelection(
    source.profiles(),
    () => location.search().profile,
    (profileId) => host.setSearch({ profile: profileId })
  );
  const profileId = () => profile.selected()?.id;

  const [collection, setCollection] = createSignal<
    EditorialCollectionId | undefined
  >(undefined);

  const browse = createBrowse(
    source,
    {
      profileId,
      tab: location.tab,
      query: () => location.search().q ?? '',
      collection,
      filters: () => {
        const search = location.search();
        return {
          category: search.category,
          compat: search.compat,
          platform: search.platform,
          access: search.access,
        };
      },
    },
    { language, device }
  );

  // On the Bots tab the id names a template, which has a screen of its own.
  const packageId = () =>
    location.tab() === 'bots' ? undefined : location.packageId();
  const bots = createBotStore(
    capabilities,
    {
      templateId: () =>
        location.tab() === 'bots' ? location.packageId() : undefined,
      query: () => location.search().q ?? '',
      profiles: profile.profiles,
    },
    (bot) => {
      host.announceBot(bot.name, bot.handle);
      host.openBotChat(bot.id);
    }
  );

  const details = source.details(() => {
    const id = profileId();
    const openId = packageId();
    return id && openId ? { profileId: id, packageId: openId } : undefined;
  });

  const detail = createMemo((): DetailView => {
    if (!packageId()) return { t: 'none' };
    const data = details.data();
    const failure = details.failure();
    if (!data) return failure ? { t: 'error', failure } : { t: 'loading' };
    return {
      t: 'ready',
      details: data,
      card: toCardModel(data, language(), device),
      permissions: permissionRows(
        data.listing.permissions,
        data.state?.grants ?? []
      ),
      failure,
    };
  });

  const change = createChangeFlow(source, profileId);
  const revoke = createRevoke(
    source,
    () => {
      const id = profileId();
      const packageId = location.packageId();
      return id && packageId ? { profileId: id, packageId } : undefined;
    },
    capabilities.newOperationId
  );

  const [checking, setChecking] = createSignal(false);
  const [slotHolders, setSlotHolders] = createSignal<SlotHolderEntry[]>([]);
  const [busySlotKey, setBusySlotKey] = createSignal<string | undefined>(
    undefined
  );
  const [packs, setPacks] = createSignal<ExtensionPack[]>([]);
  const [busyPackId, setBusyPackId] = createSignal<string | undefined>(
    undefined
  );
  const [activeTheme, setActiveThemeState] = createSignal<ActiveTheme | null>(
    null
  );
  const [busyTheme, setBusyTheme] = createSignal(false);
  const [contributionToggles, setContributionToggles] = createSignal<
    ContributionToggle[]
  >([]);
  const [busyContributionId, setBusyContributionId] = createSignal<
    string | undefined
  >(undefined);

  createEffect(() => {
    const id = profileId();
    if (!id || !source.slotHolders) {
      setSlotHolders([]);
      return;
    }
    fireAndForget(
      source.slotHolders(id).then((res) => {
        if (res.isOk()) setSlotHolders(res.value);
      }),
      'extensions'
    );
  });

  createEffect(() => {
    if (!source.packs) {
      setPacks([]);
      return;
    }
    fireAndForget(
      source.packs().then((res) => {
        if (res.isOk()) setPacks(res.value);
      }),
      'extensions'
    );
  });

  createEffect(() => {
    const id = profileId();
    if (!id || !source.activeTheme) {
      setActiveThemeState(null);
      return;
    }
    fireAndForget(
      source.activeTheme(id).then((res) => {
        if (res.isOk()) setActiveThemeState(res.value);
      }),
      'extensions'
    );
  });

  createEffect(() => {
    const id = profileId();
    const pkg = location.packageId();
    if (!id || !pkg || !source.contributionToggles) {
      setContributionToggles([]);
      return;
    }
    fireAndForget(
      source.contributionToggles(id, pkg).then((res) => {
        if (res.isOk()) setContributionToggles(res.value);
        else setContributionToggles([]);
      }),
      'extensions'
    );
  });

  const composition = createMemo(() => {
    const search = location.search();
    const narrowed =
      browse.settledQuery() ||
      search.category ||
      search.compat ||
      search.platform ||
      search.access;
    const cards = browse.cards();
    return location.tab() === 'installed' && !narrowed && cards
      ? profileComposition(cards)
      : undefined;
  });

  // Packs need every install of the profile, whatever the catalog is filtered to.
  const installs = source.catalog(() => {
    const id = profileId();
    return id && location.tab() === 'profiles' && packs().length > 0
      ? { profileId: id, query: '', scope: 'installed' }
      : undefined;
  });

  const packViews = createMemo(() => {
    const installed = installs.data();
    return packs().map((pack): PackView => {
      const items = pack.packages.map((id) => {
        const card = browse.cards()?.find((c) => c.id === id);
        return {
          id,
          name: card?.name ?? pack.names?.[id] ?? id,
          installed: installed?.some((item) => item.listing.id === id) ?? false,
        };
      });
      return {
        id: pack.id,
        name: pack.name,
        description: pack.description,
        items,
        known: installed !== undefined,
        next: installed && items.find((item) => !item.installed),
      };
    });
  });

  async function recheck(packageId: string) {
    const id = profileId();
    if (!id || checking()) return;
    setChecking(true);
    host.resume?.(packageId);
    await source.checkHealth(id, packageId);
    setChecking(false);
  }

  // The name in the dialog: from the open card, else from the catalog. A
  // finished update takes its card off the Updates list while the dialog still
  // reports the result, so the name already found is kept.
  const changeTarget = createMemo<{ id: string; name: string } | undefined>(
    (known) => {
      const phase = change.phase();
      if (phase.t === 'closed') return undefined;
      const id = phase.change.packageId;
      const open = detail();
      const view = browse.view();
      const name =
        open.t === 'ready' && open.card.id === id
          ? open.card.name
          : view.t === 'ready'
            ? view.cards.find((card) => card.id === id)?.name
            : packs().find((pack) => pack.names?.[id])?.names?.[id];
      if (name) return { id, name };
      return known?.id === id ? known : { id, name: id };
    }
  );
  const changeName = () => changeTarget()?.name ?? '';

  const changeVersions = createMemo((): ChangeVersions | undefined => {
    const phase = change.phase();
    if (phase.t === 'closed') return undefined;
    const { kind, packageId } = phase.change;
    if (kind !== 'update' && kind !== 'rollback') return undefined;
    const planned =
      phase.t === 'review' ? phase.plan.changes[0]?.version : undefined;
    const open = detail();
    const opened =
      open.t === 'ready' && open.card.id === packageId ? open : undefined;
    const card =
      opened?.card ?? browse.cards()?.find((c) => c.id === packageId);
    if (!card) return undefined;
    const to =
      planned ??
      (kind === 'update'
        ? card.availableVersion
        : (opened?.details.state?.previousVersion ?? undefined));
    if (!to) return undefined;
    const release = opened?.details.releases.find((r) => r.version === to);
    return { from: card.version, to, changes: release?.changes };
  });

  function startChange(
    card: ExtensionCardModel,
    action: PrimaryAction | SecondaryAction
  ) {
    const kind = changeForAction(action);
    if (!kind) return;
    fireAndForget(change.start({ kind, packageId: card.id }), 'extensions');
  }

  return {
    location,
    guideEnabled,
    language,
    profile,
    bots,
    openBot: host.openBot,
    openBotChat: host.openBotChat,
    browse,
    detail,
    change,
    revoke,
    checking,
    changeName,
    changeVersions,
    selectedProfile: profile.selected,
    setTab: (tab) => {
      if (tab !== 'browse') setCollection(undefined);
      host.go(tab);
    },
    setQuery: (query) => host.setSearch({ q: query || undefined }),
    collection,
    setCollection,
    openPackage: (packageId) => host.go(location.tab(), packageId),
    back: () => host.go(location.tab()),
    showSection: (section) => host.setSearch({ section }),
    runPrimary(card) {
      if (card.primaryDisabled) return;
      match(card.primary)
        .with('open', () => host.openFirstRun(card.id))
        .with('restart', () => host.restart())
        .with('connect', () => host.openConnections(card.id))
        .with('recheck', () => fireAndForget(recheck(card.id), 'extensions'))
        .with('none', () => undefined)
        .with('install', 'enable', 'update', 'remove', (action) =>
          startChange(card, action)
        )
        .exhaustive();
    },
    runSecondary(card, action) {
      if (
        action === 'diagnostics' ||
        action === 'permissions' ||
        action === 'versions'
      ) {
        if (location.packageId() !== card.id) host.go(location.tab(), card.id);
        host.setSearch({ section: action });
        return;
      }
      startChange(card, action);
    },
    recheck,
    isSuspended: (packageId) => host.isSuspended?.(packageId) ?? false,
    resume: (packageId) => host.resume?.(packageId),
    setEnabled(packageId, enabled) {
      fireAndForget(
        change.start({ kind: enabled ? 'enable' : 'disable', packageId }),
        'extensions'
      );
    },
    slotHolders,
    busySlotKey,
    setSlotHolder(slotId, qualifier, choice) {
      const id = profileId();
      if (!id || !source.setSlotHolder) return;
      const key = qualifier ? `${slotId}:${qualifier}` : slotId;
      setBusySlotKey(key);
      fireAndForget(
        source
          .setSlotHolder(id, slotId, qualifier, choice)
          .then((res) => {
            if (res.isOk()) {
              setSlotHolders((current) =>
                current.map((entry) =>
                  entry.holderKey === key ? res.value : entry
                )
              );
            }
          })
          .finally(() => setBusySlotKey(undefined)),
        'extensions'
      );
    },
    composition,
    packs: packViews,
    busyPackId,
    installPack(packId) {
      // One plan covers one package, so a pack installs member by member,
      // each with its own consent.
      const next = packViews().find((pack) => pack.id === packId)?.next;
      if (!next) return;
      setBusyPackId(packId);
      fireAndForget(
        change
          .start({ kind: 'install', packageId: next.id })
          .finally(() => setBusyPackId(undefined)),
        'extensions'
      );
    },
    activeTheme,
    busyTheme,
    setActiveTheme(input) {
      const id = profileId();
      if (!id || !source.setActiveTheme) return;
      setBusyTheme(true);
      fireAndForget(
        source
          .setActiveTheme(id, input)
          .then((res) => {
            if (res.isOk()) setActiveThemeState(res.value);
          })
          .finally(() => setBusyTheme(false)),
        'extensions'
      );
    },
    contributionToggles,
    busyContributionId,
    setContributionToggle(contributionId, disabled) {
      const id = profileId();
      const pkg = location.packageId();
      if (!id || !pkg || !source.setContributionToggle) return;
      setBusyContributionId(contributionId);
      fireAndForget(
        source
          .setContributionToggle(id, pkg, contributionId, disabled)
          .then((res) => {
            if (res.isOk()) {
              setContributionToggles((current) =>
                current.map((item) =>
                  item.contributionId === contributionId ? res.value : item
                )
              );
            }
          })
          .finally(() => setBusyContributionId(undefined)),
        'extensions'
      );
    },
  };
}

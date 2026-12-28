/** @vitest-environment jsdom */
import { chooseSelectOption } from '@app/features/settings/tests/select-helpers';
import 'fake-indexeddb/auto';
import {
  interfaceLanguageReady,
  Language,
  setInterfaceLanguage,
} from '@app/lib/i18n';
import type { SettingsTab } from '@core/constant/SettingsState';
import type { SettingsTabGroup } from '@core/constant/settingsTabsConfig';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createSignal, type JSX, type ParentProps, splitProps } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiKeys } from '../../ApiKeys';
import { createMobileSettingsState } from '../../context/mobile-settings';
import { MobileSettingsSheet } from '../../MobileSettingsSheet';
import {
  createHttpRoxAccountClient,
  type RoxAccountClient,
  type ScopeRequestContext,
} from '../api';
import {
  AccountScopeProvider,
  ContactsDirectory,
  InferenceKeys,
  InferenceUsage,
  Overview,
  PERSONAL_QUOTA_1TB_BYTES,
  ProfilePrivacy,
  RoxMail,
  ScopeSwitcher,
  SecurityDevices,
  StorageDrive,
  TEAM_BASE_QUOTA_10GB_BYTES,
  TeamWorkspace,
  useAccountScope,
} from '../index';
import type {
  AccountIdentity,
  AccountQuotasSnapshot,
  ContactItem,
  InferenceKeyMetadata,
  InferenceUsageState,
  OverviewSnapshot,
  ProfilePrivacySnapshot,
  RoxMailSnapshot,
  SecurityDevicesSnapshot,
  StoragePersonalSnapshot,
  TeamWorkspaceSnapshot,
} from '../types';

const mockBridge = vi.hoisted(() => ({
  platformFetch: vi.fn<typeof fetch>(),
  userId: 'user-member-1' as string | undefined,
  email: 'member@example.com' as string | undefined,
  userTeams: [] as Array<Record<string, unknown>>,
  currentTeam: null as Record<string, unknown> | null,
}));

vi.mock('@core/util/platformFetch', () => ({
  platformFetch: (...args: Parameters<typeof fetch>) =>
    mockBridge.platformFetch(...args),
}));

vi.mock('@core/context/user', () => ({
  useUserId: () => () => mockBridge.userId,
  useEmail: () => () => mockBridge.email,
}));

vi.mock('@queries/team/teams', () => ({
  useUserTeamsQuery: () => ({
    isSuccess: true,
    data: mockBridge.userTeams,
  }),
  useCurrentTeamQuery: () => ({
    isSuccess: mockBridge.currentTeam !== null,
    data: mockBridge.currentTeam,
  }),
}));

vi.mock('@core/mobile/virtualKeyboard', () => ({
  virtualKeyboardVisible: () => false,
}));

vi.mock('@core/constant/SettingsState', () => ({
  useSettingsState: () => ({
    selectTab: vi.fn(),
    openSettings: vi.fn(),
  }),
}));

vi.mock('@queries/user-api-keys/user-api-keys', () => ({
  useUserApiKeysQuery: () => ({
    data: [],
    isLoading: false,
    isError: false,
  }),
  useCreateUserApiKeyMutation: () => ({
    isPending: false,
    mutateAsync: vi.fn(),
  }),
  useDeleteUserApiKeyMutation: () => ({
    isPending: false,
    mutateAsync: vi.fn(),
  }),
}));

vi.mock('@ui', async () => ({
  OptionSelect: (
    await vi.importActual<typeof import('@ui/components/OptionSelect')>(
      '@ui/components/OptionSelect'
    )
  ).OptionSelect,
  cn: (...values: unknown[]) => values.filter(Boolean).join(' '),
  Layer: (props: ParentProps) => props.children,
  Surface: (props: ParentProps) => <div>{props.children}</div>,
  ComposerSurface: (props: ParentProps & { class?: string }) => (
    <div class={props.class}>{props.children}</div>
  ),
  Button: (
    props: JSX.ButtonHTMLAttributes<HTMLButtonElement> & {
      variant?: string;
      size?: string;
      tooltip?: string;
    }
  ) => {
    const [, rest] = splitProps(props, ['variant', 'size', 'tooltip']);
    return <button type={rest.type ?? 'button'} {...rest} />;
  },
  Tooltip: (props: ParentProps & { label?: string; disabled?: boolean }) => (
    <>{props.children}</>
  ),
  ToggleSwitch: (props: {
    label: string;
    checked: boolean;
    disabled?: boolean;
    onChange: (checked: boolean) => void;
  }) => (
    <input
      type="checkbox"
      role="switch"
      aria-label={props.label}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(event) => props.onChange(event.currentTarget.checked)}
    />
  ),
  Dialog: Object.assign(
    (props: ParentProps & { open?: boolean }) =>
      props.open ? <div role="dialog">{props.children}</div> : null,
    {
      Title: (props: ParentProps & { class?: string }) => (
        <h2 class={props.class}>{props.children}</h2>
      ),
      Description: (props: ParentProps & { class?: string }) => (
        <div class={props.class}>{props.children}</div>
      ),
      CloseButton: (props: JSX.ButtonHTMLAttributes<HTMLButtonElement>) => (
        <button type="button" {...props} />
      ),
    }
  ),
  Panel: Object.assign(
    (props: ParentProps & { class?: string }) => (
      <div class={props.class}>{props.children}</div>
    ),
    {
      Header: (props: ParentProps & { class?: string }) => (
        <div class={props.class}>{props.children}</div>
      ),
      Body: (props: ParentProps & { class?: string }) => (
        <div class={props.class}>{props.children}</div>
      ),
    }
  ),
}));

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const ACCOUNT_ALICE: AccountIdentity = {
  accountId: 'acct-alice',
  displayName: 'Alice Novak',
  handle: 'alice',
  externalSignInEmail: 'alice.private.login@example.com',
  teams: [
    {
      id: 'team-acme',
      name: 'Acme Studio',
      handle: 'acme',
      role: 'admin',
    },
  ],
};

const ACCOUNT_BOB: AccountIdentity = {
  accountId: 'acct-bob',
  displayName: 'Bob Orlov',
  handle: 'bob',
  externalSignInEmail: 'bob.private.login@example.org',
  teams: [],
};

function makeClient(
  overrides: Partial<RoxAccountClient> = {}
): RoxAccountClient {
  const overviews: Record<string, OverviewSnapshot> = {
    'acct-alice': {
      accountId: 'acct-alice',
      displayName: 'Alice Novak',
      handle: 'alice',
      roxEmail: 'alice@rox.one',
      profileVisibility: 'private',
      passkeyCount: 2,
      mailStatus: 'inbound_ready_outbound_pending',
      storage: {
        quotaBytes: PERSONAL_QUOTA_1TB_BYTES,
        usedPersonalBytes: 25 * 1024 ** 3,
        teamUsedFromMyShareBytes: 12 * 1024 ** 3,
        freeBytes: PERSONAL_QUOTA_1TB_BYTES - 37 * 1024 ** 3,
        pilotPoolNote: true,
      },
      inferenceKeySummary: { state: 'ready_to_claim', keyId: 'key-alice-1' },
      nextResetAt: '2026-05-01T00:00:00Z',
      delayNotice: {
        reason: 'DKIM DNS propagation in progress',
        referenceCode: 'ROX-MAIL-4021',
      },
      needsSetup: true,
      publicBio: 'Alice bio',
      showRoxEmail: false,
    },
    'acct-bob': {
      accountId: 'acct-bob',
      displayName: 'Bob Orlov',
      handle: 'bob',
      roxEmail: 'bob@rox.one',
      profileVisibility: 'public',
      passkeyCount: 1,
      mailStatus: 'send_ready',
      storage: {
        quotaBytes: PERSONAL_QUOTA_1TB_BYTES,
        usedPersonalBytes: 2 * 1024 ** 3,
        teamUsedFromMyShareBytes: 0,
        freeBytes: PERSONAL_QUOTA_1TB_BYTES - 2 * 1024 ** 3,
        pilotPoolNote: true,
      },
      inferenceKeySummary: { state: 'active', activeCount: 1 },
      nextResetAt: '2026-05-01T00:00:00Z',
      needsSetup: false,
      publicBio: 'Bob public bio',
      showRoxEmail: true,
    },
  };

  const profiles: Record<string, ProfilePrivacySnapshot> = {
    'acct-alice': {
      accountId: 'acct-alice',
      displayName: 'Alice Novak',
      handle: 'alice',
      roxEmail: 'alice@rox.one',
      bio: 'Alice saved bio',
      links: ['https://alice.example.com'],
      visibility: 'private',
      showRoxEmail: false,
      allowIndexing: false,
      publishedChannels: [
        { id: 'ch-1', name: 'Design Log', slug: 'design-log', published: true },
      ],
      dmPolicy: 'requests',
    },
    'acct-bob': {
      accountId: 'acct-bob',
      displayName: 'Bob Orlov',
      handle: 'bob',
      roxEmail: 'bob@rox.one',
      bio: 'Bob saved bio',
      links: [],
      visibility: 'private',
      showRoxEmail: false,
      allowIndexing: false,
      publishedChannels: [],
      dmPolicy: 'friends',
    },
  };

  const securityMap: Record<string, SecurityDevicesSnapshot> = {
    'acct-alice': {
      accountId: 'acct-alice',
      externalSignInEmail: 'alice.private.login@example.com',
      passkeys: [
        {
          id: 'pk-1',
          name: 'MacBook Pro',
          createdAt: '2026-01-10',
          lastUsedAt: '2026-04-01',
        },
      ],
      sessions: [
        {
          id: 'sess-1',
          deviceLabel: 'Chrome macOS',
          locationHint: 'Berlin',
          lastActiveAt: 'now',
          current: true,
        },
        {
          id: 'sess-2',
          deviceLabel: 'iPhone Safari',
          locationHint: 'Berlin',
          lastActiveAt: '2h ago',
          current: false,
        },
      ],
    },
    'acct-bob': {
      accountId: 'acct-bob',
      externalSignInEmail: 'bob.private.login@example.org',
      passkeys: [
        {
          id: 'pk-b1',
          name: 'YubiKey',
          createdAt: '2026-02-01',
          lastUsedAt: null,
        },
      ],
      sessions: [
        {
          id: 'sess-b1',
          deviceLabel: 'Firefox Linux',
          locationHint: 'Prague',
          lastActiveAt: 'now',
          current: true,
        },
      ],
    },
  };

  const storageMap: Record<string, StoragePersonalSnapshot> = {
    'acct-alice': {
      quotaBytes: PERSONAL_QUOTA_1TB_BYTES,
      usedPersonalBytes: 40 * 1024 ** 3,
      trashBytes: 2 * 1024 ** 3,
      uploadReserveBytes: 1 * 1024 ** 3,
      teamUsedFromMyShareBytes: 15 * 1024 ** 3,
      freeBytes: PERSONAL_QUOTA_1TB_BYTES - 58 * 1024 ** 3,
      pilotPoolNote: true,
      consentedCapBytes: 100 * 1024 ** 3,
      teamBaseQuotaBytes: TEAM_BASE_QUOTA_10GB_BYTES,
      teamOtherMembersContributionBytes: 20 * 1024 ** 3,
      teamCurrentUsedBytes: 45 * 1024 ** 3,
      largeFiles: [
        {
          id: 'f-1',
          name: 'alice-secret-tax-return.pdf',
          sizeBytes: 3 * 1024 ** 3,
          updatedAt: '2026-04-02',
        },
      ],
      trashItemsCount: 3,
    },
    'acct-bob': {
      quotaBytes: PERSONAL_QUOTA_1TB_BYTES,
      usedPersonalBytes: 5 * 1024 ** 3,
      trashBytes: 0,
      uploadReserveBytes: 0,
      teamUsedFromMyShareBytes: 0,
      freeBytes: PERSONAL_QUOTA_1TB_BYTES - 5 * 1024 ** 3,
      pilotPoolNote: true,
      consentedCapBytes: 0,
      teamBaseQuotaBytes: TEAM_BASE_QUOTA_10GB_BYTES,
      teamOtherMembersContributionBytes: 0,
      teamCurrentUsedBytes: 0,
      largeFiles: [
        {
          id: 'f-b1',
          name: 'bob-archive.zip',
          sizeBytes: 1 * 1024 ** 3,
          updatedAt: '2026-04-03',
        },
      ],
      trashItemsCount: 0,
    },
  };

  const keysMap: Record<string, InferenceKeyMetadata[]> = {
    'acct-alice': [
      {
        id: 'key-alice-1',
        name: 'Alice Cursor Key',
        prefix: 'rox_inf_a1',
        lastFour: '9876',
        status: 'ready_to_claim',
        limitLabel: '$25 / mo',
        lastUsedAt: null,
        createdAt: '2026-04-01',
      },
    ],
    'acct-bob': [
      {
        id: 'key-bob-1',
        name: 'Bob CLI Key',
        prefix: 'rox_inf_b2',
        lastFour: '1234',
        status: 'active',
        limitLabel: '$10 / mo',
        lastUsedAt: '2026-04-10',
        createdAt: '2026-04-01',
      },
    ],
  };

  const contactsMap: Record<
    string,
    Array<ContactItem & { externalSignInEmail?: string }>
  > = {
    'acct-alice': [
      {
        id: 'c-claire',
        handle: 'claire',
        displayName: 'Claire Moreau',
        roxEmail: 'claire@rox.one',
        showRoxEmail: true,
        externalSignInEmail: 'claire.secret.login@proton.me',
        relationship: 'friend',
        favorite: true,
        personalNote: 'Alice private note about Claire',
        personalTags: ['design'],
      },
      {
        id: 'c-dan',
        handle: 'dan',
        displayName: 'Dan Petrov',
        showRoxEmail: false,
        externalSignInEmail: 'dan.secret.login@example.net',
        relationship: 'incoming_request',
        favorite: false,
        personalNote: '',
        personalTags: [],
      },
      {
        id: 'c-eve',
        handle: 'eve',
        displayName: 'Eve K',
        showRoxEmail: false,
        relationship: 'blocked',
        favorite: false,
        personalNote: '',
        personalTags: [],
      },
    ],
    'acct-bob': [
      {
        id: 'c-frank',
        handle: 'frank',
        displayName: 'Frank Lin',
        showRoxEmail: false,
        relationship: 'following',
        favorite: false,
        personalNote: 'Bob private note',
        personalTags: ['eng'],
      },
    ],
  };

  const baseClient: RoxAccountClient = {
    fetchOverview: async (ctx) =>
      overviews[ctx.accountId] ?? overviews['acct-alice'],
    retryProvisioning: async (ctx) => ({
      ...(overviews[ctx.accountId] ?? overviews['acct-alice']),
      delayNotice: undefined,
      mailStatus: 'send_ready',
    }),
    fetchProfilePrivacy: async (ctx) =>
      profiles[ctx.accountId] ?? profiles['acct-alice'],
    updateProfilePrivacy: async (ctx, patch) => ({
      ...(profiles[ctx.accountId] ?? profiles['acct-alice']),
      ...patch,
    }),
    fetchSecurityDevices: async (ctx) =>
      securityMap[ctx.accountId] ?? securityMap['acct-alice'],
    addPasskey: async (ctx, name) => {
      const snapshot = securityMap[ctx.accountId] ?? securityMap['acct-alice'];
      return {
        ...snapshot,
        passkeys: [
          ...snapshot.passkeys,
          {
            id: 'backup-passkey',
            name,
            createdAt: '2026-04-12',
            lastUsedAt: null,
          },
        ],
      };
    },
    renamePasskey: async () => {},
    revokePasskey: async () => {},
    revokeSession: async () => {},
    revokeOtherSessions: async () => {},
    fetchRoxMail: async (ctx): Promise<RoxMailSnapshot> => ({
      accountId: ctx.accountId,
      roxAddress: `${ctx.accountId === 'acct-bob' ? 'bob' : 'alice'}@rox.one`,
      inboundStatus: 'working',
      outboundStatus: 'configuring',
      forwardingOnly: true,
      externalInboxes: [
        {
          id: 'ext-1',
          provider: 'GMAIL',
          address: 'work@example.com',
          status: 'connected',
        },
      ],
      primarySender: 'work@example.com',
    }),
    setPrimarySender: async (ctx, address) => ({
      ...(await baseClient.fetchRoxMail(ctx)),
      primarySender: address,
    }),
    retryRoxMail: async (ctx) => ({
      ...(await baseClient.fetchRoxMail(ctx)),
      outboundStatus: 'working',
      forwardingOnly: false,
    }),
    fetchStorage: async (ctx) =>
      storageMap[ctx.accountId] ?? storageMap['acct-alice'],
    updateStorageContribution: async (ctx, consentedCapBytes) => ({
      ...(storageMap[ctx.accountId] ?? storageMap['acct-alice']),
      consentedCapBytes,
    }),
    emptyTrash: async (ctx) => ({
      ...(storageMap[ctx.accountId] ?? storageMap['acct-alice']),
      trashBytes: 0,
      trashItemsCount: 0,
    }),
    fetchInferenceKeys: async (ctx) =>
      keysMap[ctx.accountId] ?? keysMap['acct-alice'],
    createInferenceKey: async (_ctx, name) => ({
      id: `key-new-${Date.now()}`,
      name,
      prefix: 'rox_inf_new',
      lastFour: '4321',
      status: 'ready_to_claim',
      limitLabel: '$10 / mo',
      lastUsedAt: null,
      createdAt: '2026-04-12',
    }),
    claimInferenceKey: async (ctx, keyId) => {
      const existing = (keysMap[ctx.accountId] ?? [])[0];
      return {
        secret: 'rox_inf_SECRET_ONE_TIME_VALUE_9999',
        key: {
          ...(existing ?? {
            id: keyId,
            name: 'Claimed Key',
            prefix: 'rox_inf_a1',
            lastFour: '9876',
            limitLabel: '$25 / mo',
            lastUsedAt: null,
            createdAt: '2026-04-01',
          }),
          id: keyId,
          status: 'active',
        },
      };
    },
    rotateInferenceKey: async (_ctx, keyId) => ({
      id: `${keyId}-rot`,
      name: 'Rotated Key',
      prefix: 'rox_inf_r1',
      lastFour: '5555',
      status: 'ready_to_claim',
      limitLabel: '$25 / mo',
      lastUsedAt: null,
      createdAt: '2026-04-12',
    }),
    revokeInferenceKey: async () => {},
    testInferenceConnection: async () => ({
      kind: 'paid_access_not_configured',
    }),
    fetchInferenceUsage: async (): Promise<InferenceUsageState> => ({
      kind: 'ready',
      currency: 'USD',
      timezone: 'UTC',
      updatedAt: '2026-04-12 10:00 UTC',
      balanceFormatted: '$42.50',
      totalCostFormatted: '$7.50',
      inputTokens: 120000,
      cachedTokens: 30000,
      outputTokens: 45000,
      errorCount: 0,
      medianLatencyMs: null,
      p95LatencyMs: 640,
      keys: [
        { id: 'key-alice-1', label: 'Alice Cursor Key' },
        { id: 'key-old', label: 'Old CI Key', revoked: true },
      ],
      models: ['gpt-5', 'claude-sonnet'],
      rows: [
        {
          date: '2026-04-11',
          keyId: 'key-alice-1',
          keyLabel: 'Alice Cursor Key',
          model: 'gpt-5',
          inputTokens: 120000,
          cachedTokens: 30000,
          outputTokens: 45000,
          cost: '7.50',
          errors: 0,
          medianLatencyMs: null,
          p95LatencyMs: 640,
        },
      ],
    }),
    fetchTeamWorkspace: async () =>
      ({
        teamId: 'team-acme',
        teamName: 'Acme Studio',
        handle: 'acme',
        viewerRole: 'admin',
        visibility: 'private',
        publishedChannels: [
          { id: 'tc-1', name: 'Announcements', slug: 'announcements' },
        ],
        inviteCode: 'JOIN-XYZ-77',
        applications: [
          {
            id: 'app-1',
            handle: 'dmitry',
            displayName: 'Dmitry Volkov',
            requestedAt: '2026-04-11',
            note: 'Joining product team',
          },
        ],
        sharedDrive: {
          baseQuotaBytes: TEAM_BASE_QUOTA_10GB_BYTES,
          totalMemberContributionBytes: 120 * 1024 ** 3,
          contributorCount: 3,
          usedBytes: 135 * 1024 ** 3,
          freeBytes: 0,
          deficitBytes: 5 * 1024 ** 3,
        },
        // Deliberate poison fields to verify Team Admin projection strips them:
        memberPersonalFiles: ['alice-secret-tax-return.pdf'],
        memberPersonalKeys: ['rox_inf_LEAKED_KEY'],
        memberPersonalUsage: '$999.99 personal spend',
        memberPersonalNotes: ['Alice private note about Claire'],
      }) as unknown as TeamWorkspaceSnapshot,
    createTeam: async (_ctx, input) => ({
      teamId: 'team-created',
      teamName: input.name,
      handle: input.handle,
      viewerRole: 'owner',
      visibility: 'private',
      publishedChannels: [],
      inviteCode: 'NEW-CODE',
      applications: [],
      sharedDrive: {
        baseQuotaBytes: TEAM_BASE_QUOTA_10GB_BYTES,
        totalMemberContributionBytes: 0,
        contributorCount: 0,
        usedBytes: 0,
        freeBytes: TEAM_BASE_QUOTA_10GB_BYTES,
        deficitBytes: 0,
      },
    }),
    joinTeam: async () => ({
      teamId: 'team-joined',
      teamName: 'Joined Team',
      handle: 'joined',
      viewerRole: 'member',
      visibility: 'private',
      publishedChannels: [],
      inviteCode: 'JOINED',
      applications: [],
      sharedDrive: {
        baseQuotaBytes: TEAM_BASE_QUOTA_10GB_BYTES,
        totalMemberContributionBytes: 0,
        contributorCount: 0,
        usedBytes: 0,
        freeBytes: TEAM_BASE_QUOTA_10GB_BYTES,
        deficitBytes: 0,
      },
    }),
    reviewJoinApplication: async (ctx, appId) => {
      const ws = (await baseClient.fetchTeamWorkspace(ctx))!;
      return {
        ...ws,
        applications: ws.applications.filter((a) => a.id !== appId),
      };
    },
    fetchContacts: async (ctx) =>
      contactsMap[ctx.accountId] ?? contactsMap['acct-alice'],
    updateContactPersonalData: async (ctx, contactId, patch) => {
      const list = contactsMap[ctx.accountId] ?? [];
      const found = list.find((c) => c.id === contactId) ?? list[0];
      return { ...found, ...patch };
    },
    updateContactRelationship: async (ctx, contactId, action) => {
      const list = contactsMap[ctx.accountId] ?? [];
      const found = list.find((c) => c.id === contactId) ?? list[0];
      const nextRel =
        action === 'block'
          ? 'blocked'
          : action === 'unblock'
            ? 'none'
            : action === 'accept_friend'
              ? 'friend'
              : action === 'remove_friend'
                ? 'none'
                : 'outgoing_request';
      return { ...found, relationship: nextRel };
    },
    reportContact: async () => {},
    ...overrides,
  };

  return baseClient;
}

beforeEach(async () => {
  localStorage.clear();
  sessionStorage.clear();
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  vi.stubGlobal('scrollTo', vi.fn());
  setInterfaceLanguage(Language.ru);
  await interfaceLanguageReady(2000);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('T22: account & Personal <-> Team scope isolation (desktop & mobile)', () => {
  it('immediately clears drafts, caches, and aborts in-flight requests on account switch and Personal <-> Team switch', async () => {
    let resolveAliceDelayed:
      | ((val: ProfilePrivacySnapshot) => void)
      | undefined;
    let aliceSignal: AbortSignal | undefined;

    const client = makeClient({
      fetchProfilePrivacy: (ctx) => {
        if (ctx.accountId === 'acct-alice') {
          aliceSignal = ctx.signal;
          return new Promise<ProfilePrivacySnapshot>((resolve) => {
            resolveAliceDelayed = resolve;
          });
        }
        return Promise.resolve({
          accountId: 'acct-bob',
          displayName: 'Bob Orlov',
          handle: 'bob',
          roxEmail: 'bob@rox.one',
          bio: 'Bob saved bio',
          links: [],
          visibility: 'private',
          showRoxEmail: false,
          allowIndexing: false,
          publishedChannels: [],
          dmPolicy: 'friends',
        });
      },
    });

    const [activeAccount, setActiveAccount] =
      createSignal<AccountIdentity>(ACCOUNT_ALICE);

    function Harness() {
      const scope = useAccountScope();
      return (
        <div>
          <ScopeSwitcher />
          <button
            type="button"
            onClick={() => scope.switchAccount(ACCOUNT_BOB)}
          >
            Switch To Bob
          </button>
          <ProfilePrivacy />
        </div>
      );
    }

    render(() => (
      <AccountScopeProvider account={activeAccount} client={client}>
        <Harness />
      </AccountScopeProvider>
    ));

    // Resolve Alice's initial load and type an unsaved draft bio.
    expect(resolveAliceDelayed).toBeDefined();
    resolveAliceDelayed!({
      accountId: 'acct-alice',
      displayName: 'Alice Novak',
      handle: 'alice',
      roxEmail: 'alice@rox.one',
      bio: 'Alice saved bio',
      links: [],
      visibility: 'private',
      showRoxEmail: false,
      allowIndexing: false,
      publishedChannels: [],
      dmPolicy: 'requests',
    });

    const bioInput = (await screen.findByRole('textbox', {
      name: 'Описание',
    })) as HTMLTextAreaElement;
    expect(bioInput.value).toBe('Alice saved bio');

    // User edits bio (unfinished draft!)
    bioInput.value = 'UNSAVED ALICE SECRET DRAFT';
    fireEvent.input(bioInput);
    expect(bioInput.value).toBe('UNSAVED ALICE SECRET DRAFT');

    // 1. Switch Personal -> Team: unfinished draft MUST disappear immediately
    // and the switcher must announce Acme Studio as the active context.
    fireEvent.click(screen.getByRole('tab', { name: 'Acme Studio' }));
    expect(screen.getByText('Активный контекст: Acme Studio')).toBeTruthy();
    expect(screen.queryByText(/Плательщик/)).toBeNull();
    expect(screen.queryByDisplayValue('UNSAVED ALICE SECRET DRAFT')).toBeNull();

    // 2. Switch back to Personal -> starts a new in-flight request for Alice,
    // then switch account to Bob BEFORE Alice's request finishes.
    fireEvent.click(screen.getByRole('tab', { name: 'Личное' }));
    const pendingAliceSignal = aliceSignal;
    const lateResolve = resolveAliceDelayed;

    setActiveAccount(ACCOUNT_BOB);
    fireEvent.click(screen.getByRole('button', { name: 'Switch To Bob' }));

    // In-flight Alice request must have been aborted immediately.
    expect(pendingAliceSignal?.aborted).toBe(true);

    // Even if the late promise resolves, Alice's data MUST NOT leak into Bob's view!
    lateResolve?.({
      accountId: 'acct-alice',
      displayName: 'STALE ALICE LEAK',
      handle: 'alice',
      roxEmail: 'alice@rox.one',
      bio: 'STALE ALICE BIO LEAK',
      links: [],
      visibility: 'private',
      showRoxEmail: false,
      allowIndexing: false,
      publishedChannels: [],
      dmPolicy: 'requests',
    });

    const bobBio = (await screen.findByRole('textbox', {
      name: 'Описание',
    })) as HTMLTextAreaElement;
    expect(bobBio.value).toBe('Bob saved bio');
    expect(screen.queryByText('STALE ALICE LEAK')).toBeNull();
    expect(screen.queryByDisplayValue('STALE ALICE BIO LEAK')).toBeNull();
    // Bob has no team -> Create & Join buttons must appear in ScopeSwitcher.
    expect(screen.getByRole('button', { name: 'Создать' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Вступить' })).toBeTruthy();
  });

  it('works on narrow mobile screen (list -> detail -> Back) and clears drafts on scope switch', async () => {
    const client = makeClient();
    const mobileState = createMobileSettingsState();
    mobileState.openSettings(undefined);

    const groups: SettingsTabGroup[] = [
      {
        id: 'personal',
        label: 'Личные',
        items: [
          {
            tab: 'Drive Storage',
            label: 'Диск',
            englishLabel: 'Drive Storage',
            icon: () => <svg />,
            keywords: [],
          },
          {
            tab: 'Team Workspace',
            label: 'Организация',
            englishLabel: 'Team Workspace',
            icon: () => <svg />,
            keywords: [],
          },
        ],
      },
    ];

    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <MobileSettingsSheet
          open={mobileState.open()}
          page={mobileState.page()}
          groups={groups}
          name="Alice Novak"
          email="alice.private.login@example.com"
          avatar={<span>A</span>}
          headerAccessory={<ScopeSwitcher compact />}
          onClose={mobileState.close}
          onNavigate={mobileState.selectPage}
          onLogout={() => {}}
          renderPage={(page: SettingsTab) =>
            page === 'Drive Storage' ? <StorageDrive /> : <TeamWorkspace />
          }
        />
      </AccountScopeProvider>
    ));

    // Mobile list view shows ScopeSwitcher + list items.
    expect(screen.getByText('Активный контекст: Личное')).toBeTruthy();
    expect(screen.queryByText(/Плательщик/)).toBeNull();
    fireEvent.click(screen.getByText('Диск'));

    // Detail screen renders StorageDrive with personal file and Back button.
    expect(await screen.findByText('alice-secret-tax-return.pdf')).toBeTruthy();
    const backBtn = screen.getByRole('button', { name: 'Назад к настройкам' });
    fireEvent.click(backBtn);

    // Back on list view -> switch to Team scope, then open Drive Storage:
    // personal files MUST NOT appear in Team scope!
    fireEvent.click(screen.getByRole('tab', { name: 'Acme Studio' }));
    fireEvent.click(screen.getByText('Диск'));
    expect(
      await screen.findByText(
        'Личные файлы и корзина видны только в личном контексте.'
      )
    ).toBeTruthy();
    expect(screen.queryByText('alice-secret-tax-return.pdf')).toBeNull();
  });

  it('prevents Team Admin from ever seeing members personal files, model keys, personal spend, or personal notes', async () => {
    const client = makeClient();

    render(() => (
      <AccountScopeProvider
        account={() => ACCOUNT_ALICE}
        initialScope="team"
        initialTeamId="team-acme"
        client={client}
      >
        <ScopeSwitcher />
        <TeamWorkspace />
        <StorageDrive />
        <InferenceKeys />
        <InferenceUsage />
        <ContactsDirectory />
      </AccountScopeProvider>
    ));

    // Team Workspace renders aggregate shared drive (10 GB base + member contributions) and deficit warning.
    expect(
      await screen.findByText('Базовая квота команды (10 ГБ)')
    ).toBeTruthy();
    expect(screen.getByText('Суммарный вклад участников')).toBeTruthy();
    expect(screen.getByText(/Режим дефицита/)).toBeTruthy();
    expect(
      screen.getByText(/https:\/\/rox\.one\/@acme\/join\/JOIN-XYZ-77/)
    ).toBeTruthy();

    // STRICT PRIVACY INVARIANT: None of the member personal data can appear anywhere in DOM!
    const bodyText = document.body.textContent ?? '';
    expect(bodyText).not.toContain('alice-secret-tax-return.pdf');
    expect(bodyText).not.toContain('rox_inf_LEAKED_KEY');
    expect(bodyText).not.toContain('Alice Cursor Key');
    expect(bodyText).not.toContain('$999.99 personal spend');
    expect(bodyText).not.toContain('Alice private note about Claire');
  });
});

describe('T22: Inference Keys, App API Keys separation, and one-time claim security', () => {
  it('clearly distinguishes App API Keys (x-macro-user-api-key) from Model Keys (Authorization: Bearer on https://api.rox.one/v1)', async () => {
    const client = makeClient();

    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <ApiKeys />
        <InferenceKeys />
      </AccountScopeProvider>
    ));

    // App API Keys distinction
    expect(
      screen.getByText('Доступ к приложению (x-macro-user-api-key)')
    ).toBeTruthy();
    expect(
      screen.getByText(
        'Нужны ключи моделей для https://api.rox.one/v1 (Authorization: Bearer)?'
      )
    ).toBeTruthy();

    // Model Keys list shows prefix + lastFour, never plaintext secret before claim.
    expect(await screen.findByText(/rox_inf_a1…9876/)).toBeTruthy();
    expect(screen.queryByText('rox_inf_SECRET_ONE_TIME_VALUE_9999')).toBeNull();

    // One-time claim reveals secret in ephemeral memory ONLY — never localStorage/sessionStorage/URL.
    fireEvent.click(screen.getByRole('button', { name: 'Получить ключ' }));
    expect(
      await screen.findByText('rox_inf_SECRET_ONE_TIME_VALUE_9999')
    ).toBeTruthy();
    expect(JSON.stringify(localStorage)).not.toContain(
      'rox_inf_SECRET_ONE_TIME_VALUE_9999'
    );
    expect(JSON.stringify(sessionStorage)).not.toContain(
      'rox_inf_SECRET_ONE_TIME_VALUE_9999'
    );
    expect(window.location.href).not.toContain(
      'rox_inf_SECRET_ONE_TIME_VALUE_9999'
    );

    // Test connection displays explicit paid-access-not-configured message.
    fireEvent.click(
      screen.getByRole('button', { name: 'Проверить подключение' })
    );
    expect(
      await screen.findByText('Ключ создан, платный доступ не настроен.')
    ).toBeTruthy();
  });

  it('wipes claimed one-time secret immediately on scope switch', async () => {
    const client = makeClient();
    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <ScopeSwitcher />
        <InferenceKeys />
      </AccountScopeProvider>
    ));

    fireEvent.click(
      await screen.findByRole('button', { name: 'Получить ключ' })
    );
    expect(
      await screen.findByText('rox_inf_SECRET_ONE_TIME_VALUE_9999')
    ).toBeTruthy();

    // Switching scope immediately wipes the ephemeral secret from memory & DOM.
    fireEvent.click(screen.getByRole('tab', { name: 'Acme Studio' }));
    expect(screen.queryByText('rox_inf_SECRET_ONE_TIME_VALUE_9999')).toBeNull();
  });
});

describe('T22: Inference Usage states (unavailable vs zero vs disabled vs ready) & safe export', () => {
  it('distinguishes unavailable (with reference code), zero balance, disabled service, and missing latency dash vs zero', async () => {
    const [usageMode, setUsageMode] = createSignal<
      'unavailable' | 'zero' | 'disabled' | 'ready'
    >('unavailable');
    const exports: Array<{ format: 'csv' | 'json'; content: string }> = [];

    const client = makeClient({
      fetchInferenceUsage: async (): Promise<InferenceUsageState> => {
        const mode = usageMode();
        if (mode === 'unavailable') {
          return { kind: 'unavailable', referenceCode: 'ROX-USG-901' };
        }
        if (mode === 'disabled') {
          return { kind: 'disabled' };
        }
        if (mode === 'zero') {
          return {
            kind: 'zero',
            currency: 'USD',
            timezone: 'UTC',
            updatedAt: '2026-04-12 10:00 UTC',
            balanceFormatted: '$0.00',
            keys: [],
            models: [],
          };
        }
        return {
          kind: 'ready',
          currency: 'USD',
          timezone: 'UTC',
          updatedAt: '2026-04-12 10:00 UTC',
          balanceFormatted: '$42.50',
          totalCostFormatted: '$7.50',
          inputTokens: 120000,
          cachedTokens: 30000,
          outputTokens: 45000,
          errorCount: 0,
          medianLatencyMs: null,
          p95LatencyMs: 640,
          keys: [
            { id: 'key-alice-1', label: 'Alice Cursor Key' },
            { id: 'key-revoked', label: 'Legacy Key', revoked: true },
          ],
          models: ['gpt-5'],
          rows: [
            {
              date: '2026-04-11',
              keyId: 'key-alice-1',
              keyLabel: 'Alice Cursor Key',
              model: 'gpt-5',
              inputTokens: 120000,
              cachedTokens: 30000,
              outputTokens: 45000,
              cost: '7.50',
              errors: 0,
              medianLatencyMs: null,
              p95LatencyMs: 640,
            },
          ],
        };
      },
    });

    function Harness() {
      const scope = useAccountScope();
      return (
        <div>
          <button
            type="button"
            onClick={() => {
              setUsageMode('zero');
              scope.invalidateCache();
            }}
          >
            Mode Zero
          </button>
          <button
            type="button"
            onClick={() => {
              setUsageMode('disabled');
              scope.invalidateCache();
            }}
          >
            Mode Disabled
          </button>
          <button
            type="button"
            onClick={() => {
              setUsageMode('ready');
              scope.invalidateCache();
            }}
          >
            Mode Ready
          </button>
          <InferenceUsage onExportGenerated={(p) => exports.push(p)} />
        </div>
      );
    }

    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <Harness />
      </AccountScopeProvider>
    ));

    // 1. Unavailable state shows reference code and explicitly does NOT fake zero spend.
    expect(await screen.findByText('Временно недоступно')).toBeTruthy();
    expect(screen.getByText('Код обращения: ROX-USG-901')).toBeTruthy();
    expect(screen.queryByText('$0.00')).toBeNull();

    // 2. Zero balance state.
    fireEvent.click(screen.getByRole('button', { name: 'Mode Zero' }));
    fireEvent.click(
      screen.getByRole('button', { name: 'Повторить безопасно' })
    );
    expect(await screen.findByText('Нулевой баланс')).toBeTruthy();
    expect(screen.getByText('$0.00')).toBeTruthy();

    // 3. Disabled service state.
    setUsageMode('disabled');
    const periodSelect = screen.getByRole('button', { name: /^Период/ });
    chooseSelectOption(periodSelect, 'Последние 7 дней');
    expect(await screen.findByText('Услуга отключена')).toBeTruthy();

    // 4. Ready state: null latency renders '—' distinct from 0 errors; CSV & JSON export omit secrets/prompts.
    setUsageMode('ready');
    chooseSelectOption(periodSelect, 'Последние 30 дней');
    expect(await screen.findByText('$42.50')).toBeTruthy();
    expect(
      document.querySelector('[data-metric="median-latency"]')?.textContent
    ).toBe('—');
    expect(
      document.querySelector('[data-metric="p95-latency"]')?.textContent
    ).toBe('640 ms');

    fireEvent.click(screen.getByRole('button', { name: 'Выгрузить CSV' }));
    fireEvent.click(screen.getByRole('button', { name: 'Выгрузить JSON' }));
    expect(exports).toHaveLength(2);
    expect(exports[0]?.content).toContain('input_tokens');
    expect(exports[0]?.content).not.toContain('SECRET');
    expect(exports[0]?.content).not.toContain('prompt');
    expect(exports[1]?.content).toContain('"inputTokens": 120000');
  });
});

describe('S9: personal model limits', () => {
  const resetAt = '2026-12-21T12:00:00Z';
  const quotas = {
    aiPaused: false,
    freeFallbackEnabled: true,
    freeFallbackModels: ['upstream-free-model-id'],
    anyFallbackActive: true,
    pools: [
      {
        familyLabel: 'Семейство Claude',
        unit: 'ru',
        windowKind: '5h',
        limitAmount: 10.25,
        usedAmount: 10.25,
        remainingAmount: 0,
        resetAt,
        fallbackActive: true,
        upstreamId: 'upstream-subscription-id',
      },
      {
        familyLabel: 'Расширенный API-баланс',
        unit: 'usd',
        windowKind: '30d',
        limitAmount: 2.5,
        usedAmount: 2.499999,
        remainingAmount: 0.000001,
        resetAt: null,
        fallbackActive: false,
        token: 'provider-secret-must-not-render',
      },
      {
        familyLabel: 'Модели для кода',
        unit: 'rpm',
        windowKind: 'unlimited',
        limitAmount: 15,
        usedAmount: 0,
        remainingAmount: 15,
        resetAt: null,
        fallbackActive: false,
      },
    ],
  };

  it('reuses the personal quota snapshot across Overview and Usage, with truthful units and reset time', async () => {
    const fetchAccountQuotas = vi.fn(async () => quotas);
    const client = makeClient({ fetchAccountQuotas });
    const [usage, setUsage] = createSignal(false);
    const { container } = render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        {usage() ? <InferenceUsage /> : <Overview />}
      </AccountScopeProvider>
    ));

    async function assertQuotas() {
      expect(
        await screen.findByRole('heading', { name: 'Личные лимиты моделей' })
      ).toBeTruthy();
      expect(await screen.findByText('Семейство Claude')).toBeTruthy();
      expect(screen.getByText(/Осталось: 0 RU/)).toBeTruthy();
      expect(screen.getByText(/Лимит: 10,25 RU/)).toBeTruthy();
      expect(screen.getByText(/Осталось: 0,000001 USD/)).toBeTruthy();
      expect(screen.getByText(/Лимит: 2,5 USD/)).toBeTruthy();
      expect(screen.getByText(/Осталось: 15 запр\.\/мин/)).toBeTruthy();
      expect(screen.getByText(/Период: 5 ч/)).toBeTruthy();
      expect(container.querySelector('time')?.dateTime).toBe(resetAt);
      expect(container.querySelector('time')?.textContent).not.toBe(resetAt);
      expect(screen.getByText(/Время сброса не указано/)).toBeTruthy();
      expect(screen.getByText('Режим бесплатных моделей активен')).toBeTruthy();
      expect(container.textContent).not.toMatch(
        /upstream-(free-model|subscription)-id|provider-secret-must-not-render/
      );
    }

    await assertQuotas();
    setUsage(true);
    await assertQuotas();
    expect(fetchAccountQuotas).toHaveBeenCalledTimes(1);
  });

  it.each([
    'stored',
    'cancelled',
    'rejected',
    'aborted',
    'blocked-origin',
  ] as const)(
    'handles a %s backup passkey ceremony without inventing a saved key',
    async (outcome) => {
      const controller = new AbortController();
      const ctx = {
        accountId: 'acct-alice',
        scopeKind: 'personal' as const,
        signal: controller.signal,
      };
      const email = 'alice@example.com';
      const passkey = {
        id: 'server-key',
        name: 'Backup',
        createdAt: '2026-04-12',
        lastUsedAt: null,
      };
      const before = Object.getOwnPropertyDescriptor(navigator, 'credentials');
      const report = vi.spyOn(console, 'warn').mockImplementation(() => {});
      const create = vi.fn(async () => {
        if (outcome === 'aborted') controller.abort();
        if (outcome === 'cancelled') return null;
        if (outcome === 'blocked-origin')
          throw new DOMException('Sensitive browser details', 'SecurityError');
        return {
          type: 'public-key',
          id: 'device-key',
          response: {
            clientDataJSON: Uint8Array.of(1).buffer,
            attestationObject: Uint8Array.of(2).buffer,
          },
        };
      });
      Object.defineProperty(navigator, 'credentials', {
        configurable: true,
        value: { create },
      });
      mockBridge.platformFetch.mockResolvedValueOnce(
        Response.json({
          challenge: 'Aw',
          attempt_id: 'issued-attempt',
          rp_id: 'example.com',
        })
      );
      if (outcome === 'stored' || outcome === 'rejected') {
        mockBridge.platformFetch.mockResolvedValueOnce(
          outcome === 'rejected'
            ? new Response('verification failed', { status: 422 })
            : Response.json({ stored: true })
        );
      }
      if (outcome === 'stored') {
        mockBridge.platformFetch.mockResolvedValueOnce(
          Response.json({
            accountId: ctx.accountId,
            externalSignInEmail: email,
            passkeys: [passkey],
            sessions: [],
          })
        );
      }
      try {
        const registration = createHttpRoxAccountClient().addPasskey(
          ctx,
          'Backup',
          email
        );
        if (outcome !== 'stored') {
          await expect(registration).rejects.toThrow();
          expect(mockBridge.platformFetch).toHaveBeenCalledTimes(
            outcome === 'rejected' ? 2 : 1
          );
          if (outcome === 'blocked-origin')
            expect(report.mock.calls).toEqual([
              ['[Rox Passkey] Browser registration failed:', 'SecurityError'],
            ]);
          return;
        }
        await expect(registration).resolves.toMatchObject({
          passkeys: [passkey],
        });
        expect(create).toHaveBeenCalledWith(
          expect.objectContaining({
            signal: ctx.signal,
            publicKey: expect.objectContaining({
              challenge: Uint8Array.of(3),
              rp: { id: 'example.com', name: 'Rox' },
            }),
          })
        );
        const calls = mockBridge.platformFetch.mock.calls;
        expect(String(calls[0]?.[0])).toMatch(
          /\/login\/passwordless\/passkey\/challenge$/
        );
        expect(JSON.parse(String(calls[0]?.[1]?.body))).toEqual({
          email,
          ceremony: 'register',
        });
        expect(String(calls[1]?.[0])).toMatch(
          /\/login\/passwordless\/passkey$/
        );
        expect(JSON.parse(String(calls[1]?.[1]?.body))).toEqual({
          email,
          credential_id: 'device-key',
          client_data_json: 'AQ',
          attestation_object: 'Ag',
          attempt_id: 'issued-attempt',
          label: 'Backup',
        });
        expect(String(calls[2]?.[0])).toMatch(/\/account\/security$/);
      } finally {
        report.mockRestore();
        if (before) Object.defineProperty(navigator, 'credentials', before);
        else Reflect.deleteProperty(navigator, 'credentials');
      }
    }
  );

  it('distinguishes loading, HTTP failure, and a successful empty response without leaking error details', async () => {
    const httpClient = createHttpRoxAccountClient();
    const response = Promise.withResolvers<Response>();
    mockBridge.platformFetch
      .mockReturnValueOnce(response.promise)
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({ ...quotas, pools: [], anyFallbackActive: false })
        )
      );
    const client = makeClient({
      fetchAccountQuotas: httpClient.fetchAccountQuotas,
    });

    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <InferenceUsage />
      </AccountScopeProvider>
    ));

    expect(await screen.findByText('Загружаем лимиты моделей…')).toBeTruthy();
    expect(screen.queryByText('Нет данных о лимитах моделей')).toBeNull();
    response.resolve(
      new Response(JSON.stringify({ message: 'upstream-secret-error' }), {
        status: 503,
      })
    );
    expect(
      await screen.findByText('Не удалось загрузить лимиты моделей')
    ).toBeTruthy();
    expect(screen.queryByText('Нет данных о лимитах моделей')).toBeNull();
    expect(document.body.textContent).not.toContain('upstream-secret-error');

    const refresh = screen.getByRole('button', { name: 'Обновить лимиты' });
    refresh.focus();
    fireEvent.click(refresh);
    expect(
      await screen.findByText('Нет данных о лимитах моделей')
    ).toBeTruthy();
    expect(document.activeElement).toBe(refresh);
  });

  it('asks once for a failing snapshot while the identity settles', async () => {
    const fetchAccountQuotas = vi.fn(async () => {
      throw new Error('unavailable');
    });
    const client = makeClient({ fetchAccountQuotas });
    const [account, setAccount] = createSignal(ACCOUNT_ALICE);

    render(() => (
      <AccountScopeProvider account={account} client={client}>
        <InferenceUsage />
      </AccountScopeProvider>
    ));
    expect(
      await screen.findByText('Не удалось загрузить лимиты моделей')
    ).toBeTruthy();

    // The teams queries settle one after another, each with a new object.
    setAccount({ ...ACCOUNT_ALICE, teams: [] });
    setAccount({ ...ACCOUNT_ALICE });
    await Promise.resolve();
    expect(fetchAccountQuotas).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole('button', { name: 'Обновить лимиты' }));
    await vi.waitFor(() => expect(fetchAccountQuotas).toHaveBeenCalledTimes(2));

    setAccount(ACCOUNT_BOB);
    await vi.waitFor(() => expect(fetchAccountQuotas).toHaveBeenCalledTimes(3));
  });

  it('shows no data when the injected client does not implement quotas', async () => {
    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={makeClient()}>
        <Overview />
      </AccountScopeProvider>
    ));

    expect(
      await screen.findByText('Нет данных о лимитах моделей')
    ).toBeTruthy();
    expect(screen.queryByText(/Осталось:/)).toBeNull();
    expect(screen.queryByText(/Режим бесплатных моделей/)).toBeNull();
  });

  it('keeps quotas in Personal and rejects a previous account’s late snapshot', async () => {
    const aliceQuotas = Promise.withResolvers<AccountQuotasSnapshot>();
    let aliceSignal: AbortSignal | undefined;
    const fetchAccountQuotas = vi.fn((ctx: ScopeRequestContext) => {
      if (ctx.accountId === ACCOUNT_ALICE.accountId) {
        aliceSignal = ctx.signal;
        return aliceQuotas.promise;
      }
      return Promise.resolve({
        ...quotas,
        anyFallbackActive: false,
        pools: [
          {
            ...quotas.pools[0],
            familyLabel: 'Лимит Боба',
            remainingAmount: 4,
            fallbackActive: false,
          },
        ],
      });
    });
    const client = makeClient({ fetchAccountQuotas });

    function Harness() {
      const scope = useAccountScope();
      return (
        <>
          <button
            type="button"
            onClick={() => scope.switchAccount(ACCOUNT_BOB)}
          >
            Switch to Bob
          </button>
          <button type="button" onClick={() => scope.switchToTeam()}>
            Switch to Team
          </button>
          <Overview />
        </>
      );
    }

    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <Harness />
      </AccountScopeProvider>
    ));
    await screen.findByText('Загружаем лимиты моделей…');
    fireEvent.click(screen.getByRole('button', { name: 'Switch to Bob' }));
    expect(aliceSignal?.aborted).toBe(true);
    expect(await screen.findByText('Лимит Боба')).toBeTruthy();
    aliceQuotas.resolve(quotas);
    await aliceQuotas.promise;
    expect(screen.queryByText('Семейство Claude')).toBeNull();
    expect(screen.getByText('Лимит Боба')).toBeTruthy();

    const personalRequests = fetchAccountQuotas.mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: 'Switch to Team' }));
    expect(screen.queryByText('Лимит Боба')).toBeNull();
    expect(
      screen.queryByRole('heading', { name: 'Личные лимиты моделей' })
    ).toBeNull();
    expect(fetchAccountQuotas).toHaveBeenCalledTimes(personalRequests);
  });
});

describe('T22: RU/EN localization, keyboard navigation, Contacts directory, Overview & Security guards', () => {
  it('switches cleanly between RU and EN across Overview, ScopeSwitcher, and Contacts', async () => {
    const client = makeClient();
    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <ScopeSwitcher />
        <Overview />
        <ContactsDirectory />
      </AccountScopeProvider>
    ));

    // Starts in Russian
    expect(await screen.findByText('Личное · Обзор')).toBeTruthy();
    expect(screen.getByText('Личное · 1 ТБ')).toBeTruthy();
    expect(
      screen.getByText('Лимит 1 ТБ, доступность зависит от общего пула пилота.')
    ).toBeTruthy();
    expect(
      screen.getByText('Приём работает, отправка настраивается')
    ).toBeTruthy();
    expect(screen.getByText('Код обращения: ROX-MAIL-4021')).toBeTruthy();

    // Switch to English
    setInterfaceLanguage(Language.en);
    await interfaceLanguageReady(2000);

    await waitFor(() => {
      expect(screen.getByText('Personal · Overview')).toBeTruthy();
      expect(screen.getByText('Personal · 1 TB Drive')).toBeTruthy();
      expect(
        screen.getByText('Receiving works, sending is being configured')
      ).toBeTruthy();
      expect(screen.getByText('Active scope: Personal')).toBeTruthy();
    });
  });

  it('supports keyboard navigation on ScopeSwitcher and Contacts tabs and never exposes external sign-in emails', async () => {
    const client = makeClient();
    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <ScopeSwitcher />
        <ContactsDirectory />
      </AccountScopeProvider>
    ));

    // Keyboard navigation on ScopeSwitcher (Personal -> Acme Studio -> Personal)
    const personalTab = screen.getByRole('tab', { name: 'Личное' });
    const teamTab = screen.getByRole('tab', { name: 'Acme Studio' });
    expect(personalTab.getAttribute('aria-selected')).toBe('true');

    fireEvent.keyDown(personalTab, { key: 'ArrowRight' });
    expect(teamTab.getAttribute('aria-selected')).toBe('true');

    fireEvent.keyDown(teamTab, { key: 'ArrowLeft' });
    expect(personalTab.getAttribute('aria-selected')).toBe('true');

    // Contacts directory loads Claire and Dan; NEVER shows external sign-in emails!
    expect(await screen.findByText(/Claire Moreau/)).toBeTruthy();
    expect(screen.getByText('claire@rox.one')).toBeTruthy();
    expect(document.body.textContent).not.toContain(
      'claire.secret.login@proton.me'
    );
    expect(document.body.textContent).not.toContain(
      'dan.secret.login@example.net'
    );

    // Keyboard ArrowRight navigates Contacts tabs (Все -> Друзья -> Заявки)
    const allTab = screen.getByRole('tab', { name: 'Все' });
    const friendsTab = screen.getByRole('tab', { name: 'Друзья' });
    const requestsTab = screen.getByRole('tab', { name: 'Заявки' });

    fireEvent.keyDown(allTab, { key: 'ArrowRight' });
    expect(friendsTab.getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByText(/Dan Petrov/)).toBeNull();
    expect(screen.getByText(/Claire Moreau/)).toBeTruthy();

    fireEvent.keyDown(friendsTab, { key: 'ArrowRight' });
    expect(requestsTab.getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText(/Dan Petrov/)).toBeTruthy();

    // End key jumps to Заблокированные tab and shows blocked Eve.
    fireEvent.keyDown(requestsTab, { key: 'End' });
    const blockedTab = screen.getByRole('tab', { name: 'Заблокированные' });
    expect(blockedTab.getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText(/Eve K/)).toBeTruthy();
  });

  it('refreshes the passkey list after an unconfirmed registration response', async () => {
    const before: SecurityDevicesSnapshot = {
      accountId: ACCOUNT_ALICE.accountId,
      externalSignInEmail: ACCOUNT_ALICE.externalSignInEmail,
      passkeys: [],
      sessions: [],
    };
    const fetchSecurityDevices = vi
      .fn()
      .mockResolvedValueOnce(before)
      .mockResolvedValueOnce({
        ...before,
        passkeys: [
          {
            id: 'saved-on-server',
            name: 'Saved backup passkey',
            createdAt: '2026-04-12',
            lastUsedAt: null,
          },
        ],
      });
    const addPasskey = vi.fn().mockRejectedValue(new Error('Response lost'));
    render(() => (
      <AccountScopeProvider
        account={() => ACCOUNT_ALICE}
        client={makeClient({ fetchSecurityDevices, addPasskey })}
      >
        <SecurityDevices />
      </AccountScopeProvider>
    ));
    const add = await screen.findByRole('button', {
      name: 'Добавить резервный ключ',
    });
    fireEvent.click(add);
    expect(await screen.findByText('Saved backup passkey')).toBeTruthy();
    expect(addPasskey).toHaveBeenCalledTimes(1);
  });

  it('protects the last passkey in SecurityDevices and displays forwarding status in RoxMail', async () => {
    const client = makeClient();
    render(() => (
      <AccountScopeProvider account={() => ACCOUNT_ALICE} client={client}>
        <SecurityDevices />
        <RoxMail />
      </AccountScopeProvider>
    ));

    // SecurityDevices shows external sign-in email separately and disables revoke on last passkey.
    expect(
      await screen.findByText('alice.private.login@example.com')
    ).toBeTruthy();
    const revokeBtn = screen.getByRole('button', {
      name: 'Отозвать',
    }) as HTMLButtonElement;
    expect(revokeBtn.disabled).toBe(true);
    expect(
      screen.getByText(
        'Последний активный passkey нельзя отозвать, чтобы не потерять доступ к аккаунту.'
      )
    ).toBeTruthy();

    // RoxMail shows forwarding badge and separate inbound/outbound statuses.
    expect(await screen.findByText('Пересылка')).toBeTruthy();
    expect(screen.getByText('Приём писем')).toBeTruthy();
    expect(screen.getByText('Отправка писем')).toBeTruthy();
  });
});

describe('RX-14 audit regressions: HTTP claim contract & least-privilege derived team role', () => {
  it('parses plaintextKeyOnce from POST /account/inference/keys/{id}/claim and keeps secret fallback', async () => {
    const claimedKey: InferenceKeyMetadata = {
      id: 'key-http-1',
      name: 'HTTP Key',
      prefix: 'rox_inf_h1',
      lastFour: '7777',
      status: 'active',
      limitLabel: '$25 / mo',
      lastUsedAt: null,
      createdAt: '2026-04-12',
    };
    const ctx: ScopeRequestContext = {
      accountId: 'acct-alice',
      scopeKind: 'personal',
      signal: new AbortController().signal,
    };

    mockBridge.platformFetch.mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          apiBaseUrl: 'https://api.rox.one/v1',
          key: claimedKey,
          plaintextKeyOnce: 'rox_inf_BACKEND_PLAINTEXT_ONCE_1234',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } }
      )
    );

    const httpClient = createHttpRoxAccountClient();
    const backendClaim = await httpClient.claimInferenceKey(ctx, 'key-http-1');
    expect(backendClaim).toEqual({
      secret: 'rox_inf_BACKEND_PLAINTEXT_ONCE_1234',
      key: claimedKey,
    });

    // Backwards compatibility with test adapters returning `{ secret, key }`.
    mockBridge.platformFetch.mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          key: claimedKey,
          secret: 'rox_inf_LEGACY_TEST_SECRET_5678',
        }),
        { status: 200, headers: { 'Content-Type': 'application/json' } }
      )
    );

    const legacyClaim = await httpClient.claimInferenceKey(ctx, 'key-http-1');
    expect(legacyClaim).toEqual({
      secret: 'rox_inf_LEGACY_TEST_SECRET_5678',
      key: claimedKey,
    });
  });

  it('defaults derived team role to member and grants admin/owner only when explicitly assigned', () => {
    mockBridge.userId = 'user-regular';
    mockBridge.email = 'regular@example.com';
    mockBridge.userTeams = [
      {
        id: 'team-plain',
        name: 'Plain Team',
        slug: 'plain',
        owner_id: 'user-someone-else',
        allow_non_admin_invites: true,
        crm_enabled: true,
        enterprise: false,
      },
      {
        id: 'team-current-member',
        name: 'Current Member Team',
        slug: 'current-member',
        owner_id: 'user-someone-else',
        allow_non_admin_invites: true,
        crm_enabled: true,
        enterprise: false,
      },
      {
        id: 'team-explicit-admin',
        name: 'Admin Team',
        slug: 'admin-team',
        owner_id: 'user-someone-else',
        role: 'admin',
        allow_non_admin_invites: true,
        crm_enabled: true,
        enterprise: false,
      },
      {
        id: 'team-owned',
        name: 'Owned Team',
        slug: 'owned-team',
        owner_id: 'user-regular',
        allow_non_admin_invites: true,
        crm_enabled: true,
        enterprise: false,
      },
    ];
    mockBridge.currentTeam = {
      team: {
        id: 'team-current-member',
        name: 'Current Member Team',
        slug: 'current-member',
        owner_id: 'user-someone-else',
        allow_non_admin_invites: true,
        crm_enabled: true,
        enterprise: false,
      },
      members: [
        {
          team_id: 'team-current-member',
          user_id: 'user-regular',
          role: 'member',
          plan: 'free',
        },
      ],
      crm_member_access: {},
    };

    let derivedTeams: AccountIdentity['teams'] = [];
    function Inspector() {
      const scope = useAccountScope();
      derivedTeams = scope.account().teams;
      return null;
    }

    render(() => (
      <AccountScopeProvider client={makeClient()}>
        <Inspector />
      </AccountScopeProvider>
    ));

    expect(derivedTeams).toEqual([
      { id: 'team-plain', name: 'Plain Team', handle: 'plain', role: 'member' },
      {
        id: 'team-current-member',
        name: 'Current Member Team',
        handle: 'current-member',
        role: 'member',
      },
      {
        id: 'team-explicit-admin',
        name: 'Admin Team',
        handle: 'admin-team',
        role: 'admin',
      },
      {
        id: 'team-owned',
        name: 'Owned Team',
        handle: 'owned-team',
        role: 'owner',
      },
    ]);
  });
});

describe('Rust backend wire-contract adapters (inference_keys, inference_usage, social contacts)', () => {
  const ctx: ScopeRequestContext = {
    accountId: '01960000-0000-7000-8000-000000000001',
    scopeKind: 'personal',
    signal: new AbortController().signal,
  };

  const jsonResponse = (body: unknown, status = 200) =>
    new Response(JSON.stringify(body), {
      status,
      headers: { 'Content-Type': 'application/json' },
    });

  it('maps Rust ListInferenceKeysHttpResponse, InferenceKeyOperationHttpResponse (create & rotate), and ClaimInferenceKeyHttpResponse', async () => {
    const httpClient = createHttpRoxAccountClient();

    // 1. GET /account/inference/keys (Rust InferenceKeyMetadata)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        apiBaseUrl: 'https://api.rox.one/v1',
        keys: [
          {
            id: 'key-rust-1',
            name: 'Starter Key',
            slot: 'default',
            keyPrefix: 'ROX_k01',
            keyLast4: '9876',
            status: 'active',
            claimable: true,
            expiresAt: null,
            limits: {
              rpm: 60,
              budgetMicroUsd: 25_000_000,
            },
            lastUsedAt: null,
            createdAt: '2026-04-10T08:00:00Z',
            apiBaseUrl: 'https://api.rox.one/v1',
          },
          {
            id: 'key-rust-2',
            name: 'CLI Key',
            keyPrefix: 'ROX_k02',
            keyLast4: '1234',
            status: 'active',
            claimable: false,
            expiresAt: null,
            limits: null,
            lastUsedAt: '2026-04-12T09:15:00Z',
            createdAt: '2026-04-01T00:00:00Z',
            apiBaseUrl: 'https://api.rox.one/v1',
          },
          {
            id: 'key-rust-3',
            name: 'Expired Key',
            keyPrefix: 'ROX_k03',
            keyLast4: '0000',
            status: 'expired',
            claimable: false,
            expiresAt: '2026-03-01T00:00:00Z',
            limits: null,
            lastUsedAt: null,
            createdAt: '2026-02-01T00:00:00Z',
            apiBaseUrl: 'https://api.rox.one/v1',
          },
        ],
      })
    );

    const listed = await httpClient.fetchInferenceKeys(ctx);
    expect(listed).toEqual([
      {
        id: 'key-rust-1',
        name: 'Starter Key',
        prefix: 'ROX_k01',
        lastFour: '9876',
        status: 'ready_to_claim',
        limitLabel: '$25.00 · 60 RPM',
        lastUsedAt: null,
        createdAt: '2026-04-10T08:00:00Z',
      },
      {
        id: 'key-rust-2',
        name: 'CLI Key',
        prefix: 'ROX_k02',
        lastFour: '1234',
        status: 'active',
        limitLabel: '—',
        lastUsedAt: '2026-04-12T09:15:00Z',
        createdAt: '2026-04-01T00:00:00Z',
      },
      {
        id: 'key-rust-3',
        name: 'Expired Key',
        prefix: 'ROX_k03',
        lastFour: '0000',
        status: 'revoked',
        limitLabel: '—',
        lastUsedAt: null,
        createdAt: '2026-02-01T00:00:00Z',
      },
    ]);

    // 2. POST /account/inference/keys (Rust InferenceKeyOperationHttpResponse)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse(
        {
          apiBaseUrl: 'https://api.rox.one/v1',
          operation: {
            operationId: 'op-create-1',
            userId: 'user-core-1',
            slot: 'custom-slot',
            state: 'ready',
            keyId: 'key-created-42',
            keyPrefix: 'ROX_new',
            keyLast4: '4321',
            envelopeExpiresAt: '2026-04-12T12:00:00Z',
            claimedAt: null,
          },
        },
        201
      )
    );

    const created = await httpClient.createInferenceKey(ctx, 'My Work Key');
    expect(created).toMatchObject({
      id: 'key-created-42',
      name: 'My Work Key',
      prefix: 'ROX_new',
      lastFour: '4321',
      status: 'ready_to_claim',
      limitLabel: '—',
      lastUsedAt: null,
    });

    // 3. POST /account/inference/keys/{id}/rotate (Rust InferenceKeyOperationHttpResponse)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        apiBaseUrl: 'https://api.rox.one/v1',
        operation: {
          operationId: 'op-rotate-1',
          userId: 'user-core-1',
          slot: 'default',
          state: 'ready',
          keyId: 'key-rotated-99',
          keyPrefix: 'ROX_rot',
          keyLast4: '5555',
          envelopeExpiresAt: '2026-04-12T13:00:00Z',
          claimedAt: null,
        },
      })
    );

    const rotated = await httpClient.rotateInferenceKey(ctx, 'key-created-42');
    expect(rotated).toMatchObject({
      id: 'key-rotated-99',
      name: 'default',
      prefix: 'ROX_rot',
      lastFour: '5555',
      status: 'ready_to_claim',
    });
    const rotateCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(rotateCall?.[0])).toContain(
      '/account/inference/keys/key-created-42/rotate'
    );
    expect(rotateCall?.[1]?.method).toBe('POST');
    expect(rotateCall?.[1]?.body).toBe('{}');

    // 4. POST /account/inference/keys/{id}/claim (Rust ClaimInferenceKeyHttpResponse)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        apiBaseUrl: 'https://api.rox.one/v1',
        plaintextKeyOnce: 'ROX_rot_PLAINTEXT_SECRET_ONCE',
        key: {
          id: 'key-rotated-99',
          name: 'Default Key',
          slot: 'default',
          keyPrefix: 'ROX_rot',
          keyLast4: '5555',
          status: 'active',
          claimable: false,
          expiresAt: null,
          limits: { tpm: 120000 },
          lastUsedAt: null,
          createdAt: '2026-04-12T10:00:00Z',
          apiBaseUrl: 'https://api.rox.one/v1',
        },
      })
    );

    const claimed = await httpClient.claimInferenceKey(ctx, 'key-rotated-99');
    expect(claimed).toEqual({
      secret: 'ROX_rot_PLAINTEXT_SECRET_ONCE',
      key: {
        id: 'key-rotated-99',
        name: 'Default Key',
        prefix: 'ROX_rot',
        lastFour: '5555',
        status: 'active',
        limitLabel: '120000 TPM',
        lastUsedAt: null,
        createdAt: '2026-04-12T10:00:00Z',
      },
    });
  });

  it('maps Rust AccountInferenceUsageReport (ready, disabled, zero) and InferenceReserveAdmission', async () => {
    const httpClient = createHttpRoxAccountClient();

    // 1. Ready usage report
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        billingDomain: 'personal_omniroute_api',
        paidAccessConfigured: true,
        statusLabel: 'Платный доступ активен',
        periodStart: '2026-04-01T00:00:00Z',
        periodEnd: '2026-04-12T00:00:00Z',
        currency: 'USD',
        timezone: 'UTC',
        granularity: 'day',
        updatedAt: '2026-04-12T10:00:00Z',
        reportingDelaySeconds: 30,
        budgetMicroUsd: 50_000_000,
        chargedMicroUsd: 7_500_000,
        providerCostMicroUsd: 3_200_000,
        reservedMicroUsd: 0,
        remainingMicroUsd: 42_500_000,
        ledgerSpentMicroUsd: 7_500_000,
        ledgerReconciled: true,
        totals: {
          requests: 120,
          errors: 2,
          tokensIn: 120_000,
          tokensCached: 30_000,
          tokensOut: 45_000,
          tokensReasoning: 5_000,
          medianLatencyMs: null,
          p95LatencyMs: 640,
        },
        byKey: [
          {
            keyId: 'key-rust-1',
            keyName: 'Starter Key',
            keyPrefix: 'ROX_k01',
            revoked: false,
            revokedAt: null,
            requests: 100,
            errors: 1,
            tokensIn: 100_000,
            tokensCached: 25_000,
            tokensOut: 40_000,
            tokensReasoning: 5_000,
            chargedMicroUsd: 6_500_000,
            providerCostMicroUsd: 2_800_000,
          },
          {
            keyId: 'key-old',
            keyName: 'Legacy Key',
            keyPrefix: 'ROX_old',
            revoked: true,
            revokedAt: '2026-04-05T00:00:00Z',
            requests: 20,
            errors: 1,
            tokensIn: 20_000,
            tokensCached: 5_000,
            tokensOut: 5_000,
            tokensReasoning: 0,
            chargedMicroUsd: 1_000_000,
            providerCostMicroUsd: 400_000,
          },
        ],
        byModel: [
          {
            model: 'gpt-4.1-mini',
            requests: 120,
            errors: 2,
            tokensIn: 120_000,
            tokensCached: 30_000,
            tokensOut: 45_000,
            tokensReasoning: 5_000,
            chargedMicroUsd: 7_500_000,
            unpricedRequests: 0,
            medianLatencyMs: null,
            p95LatencyMs: 640,
          },
        ],
        series: [
          {
            period: '2026-04-11',
            day: '2026-04-11',
            keyId: 'key-rust-1',
            keyName: 'Starter Key',
            keyPrefix: 'ROX_k01',
            keyRevokedAt: null,
            model: 'gpt-4.1-mini',
            requests: 120,
            successRequests: 118,
            errors: 2,
            clientErrorRequests: 1,
            serverErrorRequests: 1,
            tokensIn: 120_000,
            tokensCached: 30_000,
            tokensOut: 45_000,
            tokensReasoning: 5_000,
            chargedMicroUsd: 7_500_000,
            unpricedRequests: 0,
            medianLatencyMs: null,
            p95LatencyMs: 640,
          },
        ],
      })
    );

    const readyUsage = await httpClient.fetchInferenceUsage(ctx, {
      period: '30d',
      keyId: 'key-rust-1',
      model: 'gpt-4.1-mini',
    });
    expect(readyUsage).toEqual({
      kind: 'ready',
      currency: 'USD',
      timezone: 'UTC',
      updatedAt: '2026-04-12T10:00:00Z',
      balanceFormatted: '$42.50',
      totalCostFormatted: '$7.50',
      inputTokens: 120_000,
      cachedTokens: 30_000,
      outputTokens: 45_000,
      errorCount: 2,
      medianLatencyMs: null,
      p95LatencyMs: 640,
      keys: [
        { id: 'key-rust-1', label: 'Starter Key' },
        { id: 'key-old', label: 'Legacy Key', revoked: true },
      ],
      models: ['gpt-4.1-mini'],
      rows: [
        {
          date: '2026-04-11',
          keyId: 'key-rust-1',
          keyLabel: 'Starter Key',
          model: 'gpt-4.1-mini',
          inputTokens: 120_000,
          cachedTokens: 30_000,
          outputTokens: 45_000,
          cost: '7.50',
          errors: 2,
          medianLatencyMs: null,
          p95LatencyMs: 640,
        },
      ],
    });

    // 2. Disabled report (paidAccessConfigured = false)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        billingDomain: 'personal_omniroute_api',
        paidAccessConfigured: false,
        statusLabel: 'Ключ создан, платный доступ не настроен',
        periodStart: '2026-04-05T00:00:00Z',
        periodEnd: '2026-04-12T00:00:00Z',
        currency: 'USD',
        timezone: 'UTC',
        granularity: 'day',
        updatedAt: '2026-04-12T10:00:00Z',
        reportingDelaySeconds: 0,
        budgetMicroUsd: 0,
        chargedMicroUsd: 0,
        providerCostMicroUsd: null,
        reservedMicroUsd: 0,
        remainingMicroUsd: 0,
        ledgerSpentMicroUsd: 0,
        ledgerReconciled: true,
        totals: {
          requests: 0,
          errors: 0,
          tokensIn: 0,
          tokensCached: 0,
          tokensOut: 0,
          tokensReasoning: 0,
          medianLatencyMs: null,
          p95LatencyMs: null,
        },
        byKey: [],
        byModel: [],
        series: [],
      })
    );
    expect(await httpClient.fetchInferenceUsage(ctx, { period: '7d' })).toEqual(
      { kind: 'disabled' }
    );

    // 3. Zero-balance report
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        billingDomain: 'personal_omniroute_api',
        paidAccessConfigured: true,
        statusLabel: 'Платный доступ активен',
        periodStart: '2026-04-05T00:00:00Z',
        periodEnd: '2026-04-12T00:00:00Z',
        currency: 'USD',
        timezone: 'UTC',
        granularity: 'day',
        updatedAt: '2026-04-12T10:00:00Z',
        reportingDelaySeconds: 0,
        budgetMicroUsd: 0,
        chargedMicroUsd: 0,
        providerCostMicroUsd: null,
        reservedMicroUsd: 0,
        remainingMicroUsd: 0,
        ledgerSpentMicroUsd: 0,
        ledgerReconciled: true,
        totals: {
          requests: 0,
          errors: 0,
          tokensIn: 0,
          tokensCached: 0,
          tokensOut: 0,
          tokensReasoning: 0,
          medianLatencyMs: null,
          p95LatencyMs: null,
        },
        byKey: [],
        byModel: [],
        series: [],
      })
    );
    expect(await httpClient.fetchInferenceUsage(ctx, { period: '7d' })).toEqual(
      {
        kind: 'zero',
        currency: 'USD',
        timezone: 'UTC',
        updatedAt: '2026-04-12T10:00:00Z',
        balanceFormatted: '$0.00',
        keys: [],
        models: [],
      }
    );

    // 4. POST /account/inference/admission-check -> 200 admitted InferenceReserveAdmission
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        admitted: true,
        httpStatus: 200,
        reason: 'admitted',
        idempotentReplay: false,
        reservation: {
          requestId: 'TEST-1',
          userId: 'user-core-1',
          keyId: 'key-rust-1',
          modelRequested: 'auto',
          route: '/v1/chat/completions',
          streaming: false,
          estimatedInputTokens: 32,
          maxOutputTokens: 16,
          reservedMicroUsd: 2500,
          latencyMs: 42,
          state: 'reserved',
          createdAt: '2026-04-12T10:00:00Z',
          expiresAt: '2026-04-12T10:05:00Z',
        },
        remainingAccountMicroUsd: 42_497_500,
      })
    );
    expect(await httpClient.testInferenceConnection(ctx, 'key-rust-1')).toEqual(
      {
        kind: 'ok',
        estimatedCost: '$0.0025',
        latencyMs: 42,
      }
    );

    // 5. POST /account/inference/admission-check -> 402 paid_access_not_configured
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse(
        {
          code: 'paid_access_not_configured',
          message: 'Paid access is not configured for this account',
          retryable: false,
          remainingMicroUsd: 0,
        },
        402
      )
    );
    expect(await httpClient.testInferenceConnection(ctx, 'key-rust-1')).toEqual(
      {
        kind: 'paid_access_not_configured',
      }
    );

    // 6. POST /account/inference/admission-check -> 429 rate_limited
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse(
        {
          code: 'rate_limited',
          message: 'TPM limit exceeded',
          retryable: true,
          retryAfterSeconds: 23,
        },
        429
      )
    );
    const rateLimited = await httpClient.testInferenceConnection(
      ctx,
      'key-rust-1'
    );
    expect(rateLimited).toMatchObject({
      kind: 'error',
      message: 'TPM limit exceeded',
    });
  });

  it('routes contacts_service social endpoints (/social/contacts, /social/search, PUT /social/contacts/{id}, friends/blocked, /social/reports) and strips external emails', async () => {
    const httpClient = createHttpRoxAccountClient();
    const bobId = '01960000-0000-7000-8000-000000000002';

    // 1. fetchContacts('') -> GET /social/contacts (Vec<ContactBookEntryView>)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse([
        {
          target: {
            accountId: bobId,
            handle: 'bob',
            displayName: 'Bob Orlov',
            avatarUrl: null,
            roxEmail: 'bob@rox.one',
            externalLoginEmail: 'bob.private@example.org',
          },
          nickname: 'Bobby',
          privateNote: 'Design partner',
          tags: ['design', 'vip'],
          isFavorite: true,
          isFriend: true,
          createdAt: '2026-04-01T00:00:00Z',
          updatedAt: '2026-04-12T00:00:00Z',
        },
      ])
    );

    const contacts = await httpClient.fetchContacts(ctx, '   ');
    expect(String(mockBridge.platformFetch.mock.calls.at(-1)?.[0])).toMatch(
      /\/social\/contacts$/
    );
    expect(contacts).toEqual([
      {
        id: bobId,
        handle: 'bob',
        displayName: 'Bob Orlov',
        roxEmail: 'bob@rox.one',
        showRoxEmail: true,
        relationship: 'friend',
        favorite: true,
        personalNote: 'Design partner',
        personalTags: ['design', 'vip'],
      },
    ]);
    expect(JSON.stringify(contacts)).not.toContain('bob.private@example.org');

    // 2. fetchContacts('claire') -> GET /social/search?q=claire (Vec<SocialSearchHit>)
    const claireId = '01960000-0000-7000-8000-000000000003';
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse([
        {
          account: {
            accountId: claireId,
            handle: 'claire',
            displayName: 'Claire Moreau',
            avatarUrl: null,
            roxEmail: null,
            externalLoginEmail: 'claire.private@example.com',
          },
          inContactBook: false,
          nickname: null,
          isFriend: false,
        },
      ])
    );

    const searchHits = await httpClient.fetchContacts(ctx, 'claire');
    expect(String(mockBridge.platformFetch.mock.calls.at(-1)?.[0])).toMatch(
      /\/social\/search\?q=claire$/
    );
    expect(searchHits).toEqual([
      {
        id: claireId,
        handle: 'claire',
        displayName: 'Claire Moreau',
        roxEmail: undefined,
        showRoxEmail: false,
        relationship: 'none',
        favorite: false,
        personalNote: '',
        personalTags: [],
      },
    ]);
    expect(JSON.stringify(searchHits)).not.toContain(
      'claire.private@example.com'
    );

    // 3. updateContactPersonalData -> PUT /social/contacts/{id} (UpsertContactBookInput)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        target: {
          accountId: bobId,
          handle: 'bob',
          displayName: 'Bob Orlov',
          avatarUrl: null,
          roxEmail: 'bob@rox.one',
        },
        nickname: null,
        privateNote: 'Updated private note',
        tags: ['core'],
        isFavorite: false,
        isFriend: true,
        createdAt: '2026-04-01T00:00:00Z',
        updatedAt: '2026-04-12T12:00:00Z',
      })
    );

    const updated = await httpClient.updateContactPersonalData(ctx, bobId, {
      personalNote: 'Updated private note',
      personalTags: ['core'],
      favorite: false,
    });
    const upsertCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(upsertCall?.[0])).toMatch(
      new RegExp(`/social/contacts/${bobId}$`)
    );
    expect(upsertCall?.[1]?.method).toBe('PUT');
    expect(JSON.parse(String(upsertCall?.[1]?.body))).toEqual({
      privateNote: 'Updated private note',
      tags: ['core'],
      isFavorite: false,
    });
    expect(updated.personalNote).toBe('Updated private note');
    expect(updated.personalTags).toEqual(['core']);
    expect(updated.favorite).toBe(false);

    // 4. updateContactRelationship: all 5 actions against real /social/* routes
    // 4a. add_friend -> POST /social/friends/requests/{id}
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        accountLow: ctx.accountId,
        accountHigh: claireId,
        initiatorAccountId: ctx.accountId,
        status: 'pending',
        createdAt: '2026-04-12T10:00:00Z',
        updatedAt: '2026-04-12T10:00:00Z',
      })
    );
    const added = await httpClient.updateContactRelationship(
      ctx,
      claireId,
      'add_friend'
    );
    const addCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(addCall?.[0])).toMatch(
      new RegExp(`/social/friends/requests/${claireId}$`)
    );
    expect(addCall?.[1]?.method).toBe('POST');
    expect(added.relationship).toBe('outgoing_request');
    expect(added.handle).toBe('claire');

    // 4b. accept_friend -> POST /social/friends/requests/{id}/accept
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        accountLow: ctx.accountId,
        accountHigh: claireId,
        initiatorAccountId: claireId,
        status: 'accepted',
        createdAt: '2026-04-12T10:00:00Z',
        updatedAt: '2026-04-12T10:01:00Z',
      })
    );
    const accepted = await httpClient.updateContactRelationship(
      ctx,
      claireId,
      'accept_friend'
    );
    const acceptCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(acceptCall?.[0])).toMatch(
      new RegExp(`/social/friends/requests/${claireId}/accept$`)
    );
    expect(acceptCall?.[1]?.method).toBe('POST');
    expect(accepted.relationship).toBe('friend');

    // 4c. remove_friend -> DELETE /social/friends/{id}
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        accountLow: ctx.accountId,
        accountHigh: claireId,
        initiatorAccountId: claireId,
        status: 'removed',
        createdAt: '2026-04-12T10:00:00Z',
        updatedAt: '2026-04-12T10:02:00Z',
      })
    );
    const removed = await httpClient.updateContactRelationship(
      ctx,
      claireId,
      'remove_friend'
    );
    const removeCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(removeCall?.[0])).toMatch(
      new RegExp(`/social/friends/${claireId}$`)
    );
    expect(removeCall?.[1]?.method).toBe('DELETE');
    expect(removed.relationship).toBe('none');

    // 4d. block -> POST /social/blocked/{id}
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse({
        blockerAccountId: ctx.accountId,
        blockedAccountId: claireId,
        reason: null,
        createdAt: '2026-04-12T10:03:00Z',
      })
    );
    const blocked = await httpClient.updateContactRelationship(
      ctx,
      claireId,
      'block'
    );
    const blockCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(blockCall?.[0])).toMatch(
      new RegExp(`/social/blocked/${claireId}$`)
    );
    expect(blockCall?.[1]?.method).toBe('POST');
    expect(blocked.relationship).toBe('blocked');

    // 4e. unblock -> DELETE /social/blocked/{id} (204 No Content)
    mockBridge.platformFetch.mockResolvedValueOnce(
      new Response(null, { status: 204 })
    );
    const unblocked = await httpClient.updateContactRelationship(
      ctx,
      claireId,
      'unblock'
    );
    const unblockCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(unblockCall?.[0])).toMatch(
      new RegExp(`/social/blocked/${claireId}$`)
    );
    expect(unblockCall?.[1]?.method).toBe('DELETE');
    expect(unblocked.relationship).toBe('none');

    // 5. reportContact -> POST /social/reports (CreateAbuseReportInput)
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse(
        {
          id: '01960000-0000-7000-8000-000000000099',
          reporterAccountId: ctx.accountId,
          targetKind: 'account',
          targetId: claireId,
          category: 'spam',
          summary: null,
          status: 'open',
          createdAt: '2026-04-12T10:04:00Z',
        },
        201
      )
    );
    await httpClient.reportContact(ctx, claireId, 'spam');
    const reportCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(String(reportCall?.[0])).toMatch(/\/social\/reports$/);
    expect(reportCall?.[1]?.method).toBe('POST');
    expect(JSON.parse(String(reportCall?.[1]?.body))).toEqual({
      targetKind: 'account',
      targetId: claireId,
      category: 'spam',
      summary: null,
    });

    // Free-text reason normalizes to category: 'user_report' + summary
    mockBridge.platformFetch.mockResolvedValueOnce(
      jsonResponse(
        {
          id: '01960000-0000-7000-8000-000000000100',
          reporterAccountId: ctx.accountId,
          targetKind: 'account',
          targetId: claireId,
          category: 'user_report',
          summary: 'Suspicious account activity',
          status: 'open',
          createdAt: '2026-04-12T10:05:00Z',
        },
        201
      )
    );
    await httpClient.reportContact(
      ctx,
      claireId,
      'Suspicious account activity'
    );
    const freeTextReportCall = mockBridge.platformFetch.mock.calls.at(-1);
    expect(JSON.parse(String(freeTextReportCall?.[1]?.body))).toEqual({
      targetKind: 'account',
      targetId: claireId,
      category: 'user_report',
      summary: 'Suspicious account activity',
    });
  });
});

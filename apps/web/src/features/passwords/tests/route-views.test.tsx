import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal, type JSX, type ParentProps } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { personalVaultId } from '../core/personal-vault';
import { PasswordsRouteView } from '../route-views';

type TeamAnswer =
  | { status: 'pending' }
  | { status: 'error' }
  | { status: 'success'; data: { team: { id: string }; members: [] } | null };

const fixture = vi.hoisted(() => ({
  team: (): TeamAnswer => ({ status: 'pending' }),
  account: (): { userId: string; session: number } | undefined => undefined,
  refetch: vi.fn(async () => {}),
  openSettings: vi.fn(),
  createSource: vi.fn((_teamId: string, _scope: unknown) => ({})),
}));

// Passwords reads no feature flag: any read fails on these empty mocks.
vi.mock('@core/constant/featureFlags', () => ({
  ENABLE_BEARER_TOKEN_AUTH: false,
}));
vi.mock('@app/lib/analytics/posthog', () => ({}));

vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: () => ({
    get isPending() {
      return fixture.team().status === 'pending';
    },
    get isLoading() {
      return fixture.team().status === 'pending';
    },
    get isError() {
      return fixture.team().status === 'error';
    },
    get data() {
      const answer = fixture.team();
      return answer.status === 'success' ? answer.data : undefined;
    },
    refetch: fixture.refetch,
  }),
}));
vi.mock('@queries/auth', () => ({ useUserNames: () => () => [] }));
vi.mock('@queries/auth/account-scope', () => ({
  isCurrentQueryAccount: () => true,
}));
vi.mock('@queries/auth/use-query-account', () => ({
  useQueryAccount: () => () => fixture.account(),
}));
vi.mock('@core/constant/SettingsState', () => ({
  useSettingsState: () => ({ openSettings: fixture.openSettings }),
}));
vi.mock('@core/user', () => ({
  getDisplayName: () => '',
  tryRoxId: () => undefined,
}));
vi.mock('@core/user/util', () => ({ idToDisplayName: () => '' }));
vi.mock('@core/util/fireAndForget', () => ({ fireAndForget: () => {} }));
vi.mock('@app/lib/split-router', () => ({ useBeforeLeave: () => {} }));
vi.mock('@app/observability/flow', () => ({
  useFlowTrace: () => undefined,
  usePending: () => {},
}));
vi.mock('@components/app/split-layout/layoutUtils', () => ({
  useSplitPanel: () => undefined,
}));
vi.mock('@components/app/split-layout/split-router/app-route-shell', () => ({
  withAuth: (component: () => JSX.Element) => component,
  usePageViewTracking: () => {},
}));
vi.mock('@components/app/split-panel', () => ({
  SplitPanel: {
    Root: (props: ParentProps) => <>{props.children}</>,
    Body: (props: ParentProps) => <>{props.children}</>,
  },
}));
vi.mock('@app/components/view-shell', () => ({
  ViewShell: {
    Root: (props: ParentProps) => (
      <div data-testid="loading">{props.children}</div>
    ),
  },
}));
vi.mock('@app/components/view-shell/ViewSkeleton', () => ({
  ViewSkeleton: {
    Sidebar: (props: ParentProps) => <>{props.children}</>,
    Main: (props: ParentProps) => <>{props.children}</>,
    Rows: () => null,
  },
}));
vi.mock('../components/vault-blocked-state', () => ({
  VaultBlockedState: (props: { reason: string; onRetry?: () => void }) => (
    <div data-testid="blocked" data-reason={props.reason}>
      <button type="button" onClick={() => props.onRetry?.()}>
        Retry
      </button>
    </div>
  ),
}));
vi.mock('../queries/source', () => ({
  createPasswordSource: fixture.createSource,
}));
vi.mock('../queries/agent-requests', () => ({
  createAgentRequestSource: () => ({}),
}));
vi.mock('../views/vault-view', () => ({
  VaultView: () => <div>The vault</div>,
  focusFromParams: () => undefined,
}));

const VIEWER = { userId: 'viewer', session: 1 };
const team = (id: string): TeamAnswer => ({
  status: 'success',
  data: { team: { id }, members: [] },
});

beforeEach(() => {
  vi.clearAllMocks();
  fixture.team = () => ({ status: 'pending' });
  fixture.account = () => VIEWER;
});

afterEach(cleanup);

it('opens the personal vault of an account without a team', () => {
  fixture.team = () => ({ status: 'success', data: null });
  render(() => <PasswordsRouteView />);

  expect(screen.getByText('The vault')).toBeTruthy();
  expect(screen.queryByTestId('blocked')).toBeNull();
  expect(fixture.createSource).toHaveBeenCalledExactlyOnceWith(
    personalVaultId(VIEWER.userId),
    expect.anything()
  );
});

it('gives each account its own personal vault, the same one on every visit', () => {
  expect(personalVaultId('macro|Solo@Example.com ')).toBe(
    personalVaultId('macro|solo@example.com')
  );
  expect(personalVaultId('macro|solo@example.com')).not.toBe(
    personalVaultId('macro|other@example.com')
  );
});

it('moves from the personal vault to the vault of a team the account joins', () => {
  const [answer, setAnswer] = createSignal<TeamAnswer>({
    status: 'success',
    data: null,
  });
  fixture.team = answer;
  render(() => <PasswordsRouteView />);
  expect(fixture.createSource).toHaveBeenCalledExactlyOnceWith(
    personalVaultId(VIEWER.userId),
    expect.anything()
  );

  setAnswer(team('team-new'));

  expect(screen.getByText('The vault')).toBeTruthy();
  expect(fixture.createSource).toHaveBeenLastCalledWith(
    'team-new',
    expect.anything()
  );
  expect(fixture.createSource).toHaveBeenCalledTimes(2);
});

it('shows the loading frame, and opens no vault, while the team or the account is unknown', () => {
  const [answer, setAnswer] = createSignal<TeamAnswer>({ status: 'pending' });
  const [account, setAccount] = createSignal<typeof VIEWER>();
  fixture.team = answer;
  fixture.account = account;
  render(() => <PasswordsRouteView />);

  expect(screen.getByTestId('loading')).toBeTruthy();
  expect(screen.queryByTestId('blocked')).toBeNull();

  // The team answers before the account is known: still loading.
  setAnswer({ status: 'success', data: null });
  expect(screen.getByTestId('loading')).toBeTruthy();
  expect(fixture.createSource).not.toHaveBeenCalled();

  setAccount(VIEWER);
  expect(screen.getByText('The vault')).toBeTruthy();
});

it('offers a retry, and opens no personal vault, when the team could not be loaded', () => {
  fixture.team = () => ({ status: 'error' });
  render(() => <PasswordsRouteView />);

  expect(screen.getByTestId('blocked').dataset.reason).toBe('failed');
  expect(fixture.createSource).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
  expect(fixture.refetch).toHaveBeenCalledOnce();
});

it('opens the vault of the team, and a new one when the team or the account changes', () => {
  const [answer, setAnswer] = createSignal<TeamAnswer>(team('team-1'));
  const [account, setAccount] = createSignal(VIEWER);
  fixture.team = answer;
  fixture.account = account;
  render(() => <PasswordsRouteView />);

  expect(screen.getByText('The vault')).toBeTruthy();
  expect(fixture.createSource).toHaveBeenCalledExactlyOnceWith(
    'team-1',
    expect.anything()
  );

  setAnswer(team('team-2'));
  expect(fixture.createSource).toHaveBeenLastCalledWith(
    'team-2',
    expect.anything()
  );
  expect(fixture.createSource).toHaveBeenCalledTimes(2);

  setAccount({ userId: 'other-viewer', session: 2 });
  expect(fixture.createSource).toHaveBeenCalledTimes(3);
  expect(screen.getByText('The vault')).toBeTruthy();
});

it('opens the personal vault in place of the team vault when the account leaves its team', () => {
  const [answer, setAnswer] = createSignal<TeamAnswer>(team('team-1'));
  fixture.team = answer;
  render(() => <PasswordsRouteView />);
  expect(screen.getByText('The vault')).toBeTruthy();

  setAnswer({ status: 'success', data: null });

  expect(screen.getByText('The vault')).toBeTruthy();
  expect(fixture.createSource).toHaveBeenLastCalledWith(
    personalVaultId(VIEWER.userId),
    expect.anything()
  );
  expect(fixture.createSource).toHaveBeenCalledTimes(2);
});

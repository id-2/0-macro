import {
  createMemoryHistory,
  MemoryRouter,
  Route,
  useLocation,
} from '@solidjs/router';
import { fireEvent, render, screen, waitFor } from '@solidjs/testing-library';
import { Show } from 'solid-js';
import { expect, it, vi } from 'vitest';
import type { SetupStatus } from './agent-setup';
import { createAgentSetup } from './create-agent-setup';

const { readStatus } = vi.hoisted(() => ({
  readStatus: vi.fn<(signal: AbortSignal) => Promise<SetupStatus>>(),
}));
vi.mock('@core/context/user', () => ({ useUserId: () => () => 'test-user' }));
vi.mock('./agent-setup-api', () => ({ agentSetupApi: { status: readStatus } }));
vi.mock('./agent-setup-copy', () => ({ setupCopy: () => ({}) }));

it('opens an authenticated setup deep link and cancels its live read when dismissed, preserving other URL parameters', async () => {
  const history = createMemoryHistory();
  history.set({ value: '/home?agentSetup=1&keep=stable' });
  const first = Promise.withResolvers<SetupStatus>();
  readStatus.mockImplementationOnce(() => first.promise);
  readStatus.mockResolvedValue({
    mcpUrl: 'https://test.invalid/mcp',
    connection: null,
    run: null,
  });

  function Home() {
    const location = useLocation();
    const setup = createAgentSetup();
    return (
      <>
        <output>{location.search}</output>
        <Show when={setup.open()}>
          <button type="button" onClick={() => setup.show(false)}>
            Close setup
          </button>
        </Show>
      </>
    );
  }
  render(() => (
    <MemoryRouter history={history}>
      <Route path="/home" component={Home} />
    </MemoryRouter>
  ));
  await waitFor(() => expect(readStatus).toHaveBeenCalledOnce());
  expect(screen.getByRole('button', { name: 'Close setup' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Close setup' }));
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Close setup' })).toBeNull()
  );
  expect(readStatus.mock.calls[0]?.[0].aborted).toBe(true);
  expect(screen.getByText('?keep=stable')).toBeTruthy();
  first.resolve({
    mcpUrl: 'https://test.invalid/mcp',
    connection: null,
    run: null,
  });
});

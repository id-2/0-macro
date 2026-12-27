import { createRoot, createSignal, onCleanup } from 'solid-js';
import { expect, it, vi } from 'vitest';
import { useDesktopActivity } from './useDesktopActivity';

const mocks = vi.hoisted(() => ({
  manager: (() => undefined) as () => unknown,
  connect: vi.fn(),
  disconnect: vi.fn(),
}));

vi.mock('@app/lib/i18n', () => ({ interfaceLanguage: () => 'ru' }));
vi.mock('@core/util/platform', () => ({ isDesktopPlatform: () => true }));
vi.mock('@app/signal/splitLayout', () => ({
  globalSplitManager: () => mocks.manager(),
}));
vi.mock('@core/component/Toast/Toast', () => ({ toast: {} }));
vi.mock('@core/component/UploadProgress/uploadProgress', () => ({}));
vi.mock('@queries/agent-session/list-sync', () => ({
  subscribeAgentSessionRows: vi.fn(),
}));
vi.mock('@tauri-apps/api/webviewWindow', () => ({
  getCurrentWebviewWindow: () => ({ label: 'main' }),
}));
vi.mock('@app/lib/tauri/desktop-activity', () => ({
  createDesktopReporter: () => vi.fn(),
  connectDesktopActivity: (opts: unknown) => {
    mocks.connect(opts);
    onCleanup(mocks.disconnect);
  },
}));

it('retains the agent counter through layout replacement and opens a pending action once', () => {
  const [viewer, setViewer] = createSignal<string | undefined>('viewer');
  const [manager, setManager] = createSignal<{ openWithSplit: () => void }>();
  mocks.manager = manager;
  const openWithSplit = vi.fn();
  const dispose = createRoot((dispose) => {
    useDesktopActivity(viewer);
    return dispose;
  });
  try {
    expect(mocks.connect).toHaveBeenCalledOnce();
    const open = mocks.connect.mock.calls[0][0].open;
    open('agents');
    expect(openWithSplit).not.toHaveBeenCalled();
    setManager({ openWithSplit });
    setManager(undefined);
    setManager({ openWithSplit });
    expect(mocks.connect).toHaveBeenCalledOnce();
    expect(mocks.disconnect).not.toHaveBeenCalled();
    expect(openWithSplit).toHaveBeenCalledOnce();
    open('agents');
    expect(openWithSplit).toHaveBeenCalledTimes(2);
    setManager(undefined);
    open('agents');
    setViewer(undefined);
    setManager({ openWithSplit });
    expect(mocks.disconnect).toHaveBeenCalledOnce();
    expect(openWithSplit).toHaveBeenCalledTimes(2);
  } finally {
    dispose();
  }
});

import { createSignal } from 'solid-js';

export type WakeLockStatus = 'off' | 'active' | 'unsupported';
export type DurationPresetValue =
  | '15'
  | '30'
  | '60'
  | '120'
  | '240'
  | '480'
  | 'indefinite';

export interface WakeLockSentinelLike {
  readonly released?: boolean;
  release(): Promise<void>;
  addEventListener?(type: 'release', listener: () => void): void;
  removeEventListener?(type: 'release', listener: () => void): void;
}

export interface WakeLockApiLike {
  request(type: 'screen'): Promise<WakeLockSentinelLike>;
}

export interface KeepAwakeState {
  readonly status: WakeLockStatus;
  readonly durationMinutes: number;
  readonly indefinite: boolean;
  readonly remainingSeconds: number | undefined;
  readonly errorKey: string | undefined;
}

export const MIN_DURATION_MINUTES = 15;
export const MAX_DURATION_MINUTES = 480;

export function clampDurationMinutes(minutes: number): number {
  if (!Number.isFinite(minutes)) return 60;
  return Math.min(
    MAX_DURATION_MINUTES,
    Math.max(MIN_DURATION_MINUTES, Math.round(minutes))
  );
}

export function formatRemainingSeconds(seconds: number | undefined): string {
  if (seconds === undefined) return '';
  const clamped = Math.max(0, Math.floor(seconds));
  const hrs = Math.floor(clamped / 3600);
  const mins = Math.floor((clamped % 3600) / 60);
  const secs = clamped % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  if (hrs > 0) return `${hrs}:${pad(mins)}:${pad(secs)}`;
  return `${pad(mins)}:${pad(secs)}`;
}

export function detectWakeLockApi(): WakeLockApiLike | undefined {
  if (typeof navigator === 'undefined') return undefined;
  const nav = navigator as Navigator & { wakeLock?: Partial<WakeLockApiLike> };
  if (nav.wakeLock && typeof nav.wakeLock.request === 'function') {
    return nav.wakeLock as WakeLockApiLike;
  }
  return undefined;
}

export class WakeLockManager {
  private sentinel: WakeLockSentinelLike | undefined;
  private intervalId: ReturnType<typeof setInterval> | undefined;
  private expiresAtMs: number | undefined;
  private releaseListener: (() => void) | undefined;
  private readonly getApi: () => WakeLockApiLike | undefined;
  private readonly nowMs: () => number;

  private readonly stateSignal = createSignal<KeepAwakeState>({
    status: 'off',
    durationMinutes: 60,
    indefinite: false,
    remainingSeconds: undefined,
    errorKey: undefined,
  });

  constructor(
    getApi: () => WakeLockApiLike | undefined = detectWakeLockApi,
    nowMs: () => number = () => Date.now()
  ) {
    this.getApi = getApi;
    this.nowMs = nowMs;
    if (!this.getApi()) {
      this.setState((prev) => ({ ...prev, status: 'unsupported' }));
    }
  }

  private get state(): KeepAwakeState {
    return this.stateSignal[0]();
  }

  private setState(updater: (prev: KeepAwakeState) => KeepAwakeState): void {
    this.stateSignal[1](updater);
  }

  readState(): KeepAwakeState {
    return this.stateSignal[0]();
  }

  isSupported(): boolean {
    return this.getApi() !== undefined;
  }

  setDurationMinutes(minutes: number): void {
    const clamped = clampDurationMinutes(minutes);
    this.setState((prev) => ({
      ...prev,
      durationMinutes: clamped,
      indefinite: false,
    }));
  }

  setIndefinite(indefinite: boolean): void {
    this.setState((prev) => ({ ...prev, indefinite }));
  }

  applyPreset(preset: DurationPresetValue): void {
    if (preset === 'indefinite') {
      this.setIndefinite(true);
      return;
    }
    this.setDurationMinutes(Number.parseInt(preset, 10));
  }

  async enable(): Promise<{ ok: boolean; toastKey: string }> {
    const api = this.getApi();
    if (!api) {
      this.stopTimer();
      this.setState((prev) => ({
        ...prev,
        status: 'unsupported',
        remainingSeconds: undefined,
        errorKey: 'ui_unsupported_detail',
      }));
      return { ok: false, toastKey: 'ui_unsupported_toast' };
    }

    await this.release();

    try {
      const sentinel = await api.request('screen');
      this.sentinel = sentinel;
      const onRelease = () => {
        if (this.sentinel === sentinel) {
          this.sentinel = undefined;
          this.stopTimer();
          this.expiresAtMs = undefined;
          this.setState((prev) => ({
            ...prev,
            status: 'off',
            remainingSeconds: undefined,
          }));
        }
      };
      this.releaseListener = onRelease;
      sentinel.addEventListener?.('release', onRelease);

      if (this.state.indefinite) {
        this.expiresAtMs = undefined;
        this.setState((prev) => ({
          ...prev,
          status: 'active',
          remainingSeconds: undefined,
          errorKey: undefined,
        }));
      } else {
        const durationSeconds = this.state.durationMinutes * 60;
        this.expiresAtMs = this.nowMs() + durationSeconds * 1000;
        this.setState((prev) => ({
          ...prev,
          status: 'active',
          remainingSeconds: durationSeconds,
          errorKey: undefined,
        }));
        this.startTimer();
      }
      return { ok: true, toastKey: 'ui_enabled_toast' };
    } catch {
      this.sentinel = undefined;
      this.stopTimer();
      this.setState((prev) => ({
        ...prev,
        status: 'off',
        remainingSeconds: undefined,
        errorKey: 'ui_failed_toast',
      }));
      return { ok: false, toastKey: 'ui_failed_toast' };
    }
  }

  async release(): Promise<void> {
    this.stopTimer();
    this.expiresAtMs = undefined;
    const current = this.sentinel;
    const listener = this.releaseListener;
    this.sentinel = undefined;
    this.releaseListener = undefined;
    if (current) {
      if (listener) {
        current.removeEventListener?.('release', listener);
      }
      try {
        await current.release();
      } catch {
        // Ignore already-released sentinel errors.
      }
    }
    const supported = this.getApi() !== undefined;
    this.setState((prev) => ({
      ...prev,
      status: supported ? 'off' : 'unsupported',
      remainingSeconds: undefined,
      errorKey: supported ? undefined : prev.errorKey,
    }));
  }

  async toggle(): Promise<{ ok: boolean; toastKey: string }> {
    if (this.state.status === 'active') {
      await this.release();
      return { ok: true, toastKey: 'ui_released_toast' };
    }
    return this.enable();
  }

  tick(): void {
    if (this.expiresAtMs === undefined || this.state.status !== 'active') {
      return;
    }
    const remaining = Math.ceil((this.expiresAtMs - this.nowMs()) / 1000);
    if (remaining <= 0) {
      void this.release();
      return;
    }
    this.setState((prev) => ({ ...prev, remainingSeconds: remaining }));
  }

  private startTimer(): void {
    this.stopTimer();
    this.intervalId = setInterval(() => this.tick(), 1000);
  }

  private stopTimer(): void {
    if (this.intervalId !== undefined) {
      clearInterval(this.intervalId);
      this.intervalId = undefined;
    }
  }

  async destroy(): Promise<void> {
    await this.release();
  }
}

let sharedManager: WakeLockManager | undefined;

export function getWakeLockManager(): WakeLockManager {
  if (!sharedManager) {
    sharedManager = new WakeLockManager();
  }
  return sharedManager;
}

export function setWakeLockManagerForTest(
  manager: WakeLockManager | undefined
): void {
  sharedManager = manager;
}

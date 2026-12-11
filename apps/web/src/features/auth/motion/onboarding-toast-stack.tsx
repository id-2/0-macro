import { createSignal, For, Show } from 'solid-js';

const STORAGE_KEY = 'rox:onboarding-feedback-toasts';

export type OnboardingToastItem = {
  id: number;
  title: string;
  description: string;
};

function readInitialEnabled(): boolean {
  try {
    if (typeof window === 'undefined' || !window.localStorage) return true;
    return window.localStorage.getItem(STORAGE_KEY) !== 'false';
  } catch {
    return true;
  }
}

const [toastsEnabled, setToastsEnabledSignal] = createSignal(
  readInitialEnabled()
);
const [toastItems, setToastItems] = createSignal<OnboardingToastItem[]>([]);
let nextToastId = 1;
const timers = new Map<number, number>();

export function onboardingToastsEnabled(): boolean {
  return toastsEnabled();
}

export function setOnboardingToastsEnabled(enabled: boolean) {
  setToastsEnabledSignal(enabled);
  try {
    window.localStorage.setItem(STORAGE_KEY, String(enabled));
  } catch {
    // Ignore restricted storage
  }
  if (!enabled) {
    clearOnboardingToasts();
  }
}

export function dismissOnboardingToast(id: number) {
  const timer = timers.get(id);
  if (timer !== undefined) {
    window.clearTimeout(timer);
    timers.delete(id);
  }
  setToastItems((current) => current.filter((item) => item.id !== id));
}

export function clearOnboardingToasts() {
  for (const timer of timers.values()) {
    window.clearTimeout(timer);
  }
  timers.clear();
  setToastItems([]);
}

/**
 * Push a stacked onboarding feedback notification (e.g. username claimed,
 * @rox.one mailbox reserved, organization created). Respects user ON/OFF toggle.
 */
export function pushOnboardingToast(title: string, description: string) {
  if (!toastsEnabled()) return;
  const id = nextToastId;
  nextToastId += 1;
  setToastItems((current) =>
    [{ id, title, description }, ...current].slice(0, 5)
  );
  if (typeof window !== 'undefined') {
    const timer = window.setTimeout(() => dismissOnboardingToast(id), 7500);
    timers.set(id, timer);
  }
}

/**
 * Motion.dev-inspired 3D stacked notification deck with a subtle ON/OFF toggle
 * shown during sign-up and onboarding flows.
 */
export function OnboardingToastStack() {
  const [hovered, setHovered] = createSignal(false);

  const toggle = () => {
    const next = !toastsEnabled();
    setOnboardingToastsEnabled(next);
    if (next) {
      pushOnboardingToast(
        'Setup notifications enabled',
        'Showing live sign-up and workspace progress'
      );
    }
  };

  return (
    <>
      <button
        type="button"
        onClick={toggle}
        data-onboarding-toasts-toggle={String(toastsEnabled())}
        aria-pressed={toastsEnabled()}
        title="Toggle interactive setup notifications"
        class="fixed top-4 right-4 z-50 inline-flex items-center gap-2 rounded-full border border-ink/10 bg-white/75 px-3 py-1.5 font-['Inter',sans-serif] text-[11.5px] font-normal text-ink/75 backdrop-blur-md transition-colors hover:bg-white/90 hover:text-ink"
      >
        <span
          aria-hidden="true"
          class="size-2 shrink-0 rounded-full transition-colors"
          style={{
            'background-color': toastsEnabled()
              ? '#10b981'
              : 'rgba(35, 43, 53, 0.3)',
          }}
        />
        <span>{toastsEnabled() ? 'Toasts: ON' : 'Toasts: OFF'}</span>
      </button>

      <Show when={toastItems().length > 0}>
        <div
          aria-live="polite"
          onMouseEnter={() => setHovered(true)}
          onMouseLeave={() => setHovered(false)}
          class="fixed right-4 bottom-4 z-50 w-[min(332px,calc(100vw-2rem))] pointer-events-auto"
          style={{ height: `${Math.max(76, toastItems().length * 72)}px` }}
        >
          <For each={toastItems()}>
            {(item, index) => {
              const i = () => index();
              const visible = () => i() < 4;
              const y = () => (hovered() ? -(i() * 68) : -(i() * 11));
              const scale = () =>
                hovered() ? 1 : Math.max(0.84, 1 - i() * 0.055);
              const opacity = () =>
                visible() ? (hovered() ? 1 : Math.max(0.38, 1 - i() * 0.2)) : 0;
              return (
                <button
                  type="button"
                  onClick={() => dismissOnboardingToast(item.id)}
                  class="absolute inset-x-0 bottom-0 flex w-full items-center gap-3 rounded-2xl border border-ink/10 bg-white/88 px-3.5 py-3 text-left shadow-[0_14px_32px_-16px_rgba(35,43,53,0.24)] backdrop-blur-md transition-[transform,opacity] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                  style={{
                    'z-index': String(100 - i()),
                    transform: `translate3d(0, ${y()}px, 0) scale(${scale()})`,
                    opacity: String(opacity()),
                    'transform-origin': 'bottom center',
                  }}
                >
                  <span
                    aria-hidden="true"
                    class="flex size-7 shrink-0 items-center justify-center rounded-lg"
                    style={{
                      'background-color': 'rgba(16, 185, 129, 0.13)',
                      color: '#059669',
                    }}
                  >
                    <svg
                      width="14"
                      height="14"
                      viewBox="0 0 24 24"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2.2"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                    >
                      <path d="M5 12.5 10 17.5 19 7.5" />
                    </svg>
                  </span>
                  <span class="min-w-0 flex-1">
                    <span class="block truncate font-['Inter',sans-serif] text-[12.5px] font-medium text-ink">
                      {item.title}
                    </span>
                    <span class="mt-0.5 block truncate font-['Inter',sans-serif] text-[11.5px] font-light text-ink-muted">
                      {item.description}
                    </span>
                  </span>
                </button>
              );
            }}
          </For>
        </div>
      </Show>
    </>
  );
}

import { markMaterial } from '@core/identity/material';
import { type RoxStage, roxOverview } from '@core/rox-activity';
import { isPlatform } from '@core/util/platform';
import { subscribeAgentSessionRows } from '@queries/agent-session/list-sync';
import { makePersisted } from '@solid-primitives/storage';
import { invoke } from '@tauri-apps/api/core';
import {
  type Accessor,
  createEffect,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import { createActivityReporter } from './activity-reporter';
import { createActivitySnapshot } from './desktop-activity';

declare global {
  interface Window {
    __ROX_IOS_ACTIVITY__?: boolean;
  }
}

export function hasActivityExtension() {
  return (
    typeof window !== 'undefined' &&
    window.__ROX_IOS_ACTIVITY__ === true &&
    isPlatform('ios')
  );
}

type Visibility = 'off' | 'status' | 'numbers';
const [activityVisibility, setVisibility] = createSignal<Visibility>('off');

export { activityVisibility };

let persist: ((value: Visibility) => void) | undefined;
export function setActivityVisibility(value: Visibility) {
  persist?.(value);
}

type Snapshot = ReturnType<
  ReturnType<typeof createActivitySnapshot>['snapshot']
>;

function phaseOf(snapshot: Snapshot, stage: RoxStage) {
  if (snapshot.waiting || stage === 'approval') return 'decision';
  if (snapshot.failed || snapshot.transfer === 'error' || stage === 'error')
    return 'failure';
  if (snapshot.downloads) return 'downloading';
  if (snapshot.uploads) return 'uploading';
  if (snapshot.running) return 'working';
  if (stage === 'paused') return 'waiting';
  if (snapshot.transfer === 'success' || stage === 'done') return 'success';
  return 'idle';
}

export function widgetStatus(
  snapshot: Snapshot,
  stage: RoxStage,
  details: Visibility
) {
  if (details === 'off') return { phase: 'off' } as const;
  const phase = phaseOf(snapshot, stage);
  const material = markMaterial();
  if (details === 'status') return { phase, material };

  // A single measured task must not imply a percentage for a group.
  let percent: number | undefined;
  if (phase === 'working' && snapshot.running === 1)
    percent = snapshot.progress[0];
  if (phase === 'uploading' && snapshot.uploads === 1)
    percent = snapshot.uploadProgress[0];
  return {
    phase,
    material,
    ...(phase === 'working' && { agents: Math.min(65535, snapshot.running) }),
    ...(percent !== undefined &&
      Number.isInteger(percent) &&
      percent >= 0 &&
      percent <= 100 && { percent }),
  };
}

type Status = ReturnType<typeof widgetStatus> & { startLive?: boolean };

function ongoing({ phase }: Status) {
  return (
    phase !== 'off' &&
    phase !== 'idle' &&
    phase !== 'success' &&
    phase !== 'failure'
  );
}

export function useIOSActivity(viewer: Accessor<string | undefined>) {
  if (!hasActivityExtension()) return;
  connectIOSActivity(viewer, subscribeAgentSessionRows, (payload) =>
    invoke('plugin:notifications|publish_activity', { payload })
  );
}

export function connectIOSActivity(
  viewer: Accessor<string | undefined>,
  subscribeRows: typeof subscribeAgentSessionRows,
  send: (payload: Status) => Promise<void>
) {
  const publish = createActivityReporter(
    send,
    (payload) => payload.phase === 'off',
    'ios-activity'
  );
  createEffect(
    on(viewer, (user) => {
      if (!user) {
        publish({ phase: 'off' });
        return;
      }
      const [read, write] = makePersisted(createSignal<Visibility>('off'), {
        name: 'rox-widget-visibility:' + user,
        deserialize(value) {
          if (value === '"numbers"') return 'numbers';
          return value === '"status"' ? 'status' : 'off';
        },
      });
      persist = write;
      createEffect(() => setVisibility(read()));

      // Keep counting locally when disabled so that opting in mid-turn works.
      const { snapshot } = createActivitySnapshot(user, subscribeRows);
      let previous: Status | undefined;
      let timer: ReturnType<typeof setTimeout> | undefined;
      let last = 0;
      function report(refresh = false) {
        const choice = read();
        const status =
          choice === 'off'
            ? ({ phase: 'off' } as const)
            : widgetStatus(snapshot(), roxOverview().stage, choice);
        clearTimeout(timer);
        if (!refresh && JSON.stringify(previous) === JSON.stringify(status))
          return;
        const now = Date.now();
        const elapsed = now - last;
        // Transfer frames can arrive faster than WidgetKit can display them.
        // Never delay a hidden count, an alert, a theme choice or a reset.
        if (
          !refresh &&
          previous &&
          previous.phase === status.phase &&
          (status.phase === 'working' || status.phase === 'uploading') &&
          'material' in previous &&
          previous.material === status.material &&
          'percent' in previous &&
          'percent' in status &&
          elapsed >= 0 &&
          elapsed < 1000
        ) {
          timer = setTimeout(() => report(), 1000 - elapsed);
          return;
        }
        previous = status;
        last = now;
        // The native publisher checks authorization and reuses any live card.
        publish(
          ongoing(status) && !document.hidden
            ? { ...status, startLive: true }
            : status,
          refresh
        );
      }
      createEffect(() => report());
      const resume = () => {
        if (!document.hidden && read() !== 'off') report(true);
      };
      const heartbeat = setInterval(() => {
        if (previous && ongoing(previous)) resume();
      }, 120000);
      document.addEventListener('visibilitychange', resume);
      onCleanup(() => {
        persist = undefined;
        setVisibility('off');
        clearTimeout(timer);
        clearInterval(heartbeat);
        document.removeEventListener('visibilitychange', resume);
        publish({ phase: 'off' });
      });
    })
  );
}

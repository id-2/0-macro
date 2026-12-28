import { Telemetry } from '@rox-one/observability';
import { cn } from '@ui';
import {
  type Component,
  createSignal,
  ErrorBoundary,
  type JSX,
  type ParentProps,
  Show,
} from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { SidebarRail } from './sidebar-rail';
import { TopNavBar } from './top-nav-bar';

export type NavigationLayoutProps = ParentProps<{
  visible: boolean;
  /** The person's preference; the rail still shows if the top bar throws. */
  top: boolean;
  style?: JSX.CSSProperties;
  classList?: Record<string, boolean>;
  topBar?: Component;
}>;

/**
 * Places the app navigation beside or above the page. The position is saved on
 * the device, so a top bar that throws would lock the person out on every
 * load. The rail takes its place instead, which keeps the settings in reach.
 * The preference stays, so the next load tries the top bar again.
 */
export function NavigationLayout(props: NavigationLayoutProps) {
  const [topFailed, setTopFailed] = createSignal(false);
  const showTop = () => props.visible && props.top && !topFailed();

  return (
    <div
      class={cn('min-h-0 flex-1 flex', showTop() ? 'flex-col' : 'flex-row')}
      style={props.style}
      classList={props.classList}
    >
      <Show when={props.visible}>
        <Show when={showTop()} fallback={<SidebarRail />}>
          <ErrorBoundary
            fallback={(error) => {
              Telemetry.error(error, { surface: 'top-nav-bar' });
              // No signal write inside the render that swaps the bar out.
              queueMicrotask(() => setTopFailed(true));
              return null;
            }}
          >
            <Dynamic component={props.topBar ?? TopNavBar} />
          </ErrorBoundary>
        </Show>
      </Show>
      {props.children}
    </div>
  );
}

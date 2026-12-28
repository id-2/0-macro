import { ViewShell } from '@app/components/view-shell';
import type { JSX } from 'solid-js';

/** One messenger's page in External's main pane, under its name. */
export function ExternalPage(props: {
  title: string;
  /** Back, on touch. */
  leading?: JSX.Element;
  children: JSX.Element;
}) {
  return (
    <>
      <ViewShell.TopBar>
        <h1 class="min-w-0 flex-1 truncate px-1 text-sm font-semibold tracking-[-0.03em] text-ink">
          {props.title}
        </h1>
      </ViewShell.TopBar>
      <ViewShell.Header class="hidden touch:block touch:pb-2">
        <div class="flex items-center gap-1">
          {props.leading}
          <h1 class="text-lg font-semibold text-ink">{props.title}</h1>
        </div>
      </ViewShell.Header>
      <ViewShell.Content
        class="overflow-y-auto pb-4 touch:pb-(--mobile-content-inset-bottom)"
        style={{ '--mobile-content-inset-top': '0px' }}
      >
        {props.children}
      </ViewShell.Content>
    </>
  );
}

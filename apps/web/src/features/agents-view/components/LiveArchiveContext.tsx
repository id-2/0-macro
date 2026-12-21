import { interfaceLanguage } from '@app/lib/i18n';
import { useSplitPanel } from '@components/app/split-layout/layoutUtils';
import { useUserId } from '@core/context/user';
import { useQuery } from '@tanstack/solid-query';
import { Show } from 'solid-js';
import { getLiveArchiveContext } from '../core/imported-archives';
import {
  AGENTS_ARCHIVE_PATH,
  importedArchiveIdSchema,
  importedArchiveRouteId,
} from '../core/route';

/** The source archive is linked, never replayed into the live transcript. */
export function LiveArchiveContext(props: {
  sessionId?: string;
  ownerId?: string;
}) {
  const userId = useUserId();
  const sessionId = () => {
    const parsed = importedArchiveIdSchema.safeParse(props.sessionId);
    return parsed.success ? parsed.data : undefined;
  };
  return (
    <Show when={userId() === props.ownerId && userId()} keyed>
      {(ownerId) => (
        <Show when={sessionId()} keyed>
          {(id) => <LiveArchiveLink sessionId={id} ownerId={ownerId} />}
        </Show>
      )}
    </Show>
  );
}

function LiveArchiveLink(props: { sessionId: string; ownerId: string }) {
  const panel = useSplitPanel();
  const context = useQuery(() => {
    const id = props.sessionId;
    return {
      queryKey: ['agent-archive-context', props.ownerId, id],
      queryFn: ({ signal }) => getLiveArchiveContext(id, signal),
      staleTime: 60_000,
      retry: false,
    };
  });
  const archiveId = () => {
    if (context.isPending) return;
    const parsed = importedArchiveIdSchema.safeParse(context.data?.archiveId);
    return parsed.success ? parsed.data : undefined;
  };
  return (
    <Show when={archiveId()}>
      {(id) => (
        <div class="shrink-0 px-4 py-2 text-xs text-ink-muted">
          <a
            href={`/${AGENTS_ARCHIVE_PATH}/${id()}`}
            class="underline underline-offset-2 hover:text-ink"
            onClick={(event) => {
              if (
                !panel ||
                event.metaKey ||
                event.ctrlKey ||
                event.shiftKey ||
                event.altKey
              )
                return;
              event.preventDefault();
              panel.handle.replace({
                next: { type: 'component', id: importedArchiveRouteId(id()) },
                referredFrom: 'agents',
              });
            }}
          >
            {interfaceLanguage() === 'en' ? 'Open source archive' : 'Открыть исходный архив'}
          </a>
        </div>
      )}
    </Show>
  );
}

import { useEmailTabAvailability } from '@app/features/email-view/tab-availability';
import {
  type HomeEntities,
  useHomeEntities,
} from '@app/features/home/queries/use-home-lists';
import {
  defineQueryFilters,
  soupInputFromQuery,
} from '@app/features/next-soup/filters/filter-store';
import { fireAndForget } from '@core/util/fireAndForget';
import { useEmailFocusQuery } from '@queries/email/focus';
import { useEmailLinksQuery } from '@queries/email/link';
import { queryReadyGate } from '@queries/gate';
import { createMemo } from 'solid-js';
import type { BriefContext } from '../context/brief-context';
import { type BriefSection, mailReason } from '../core/brief';
import { failedStatus } from './access-refusal';
import {
  createDay,
  entitySection,
  READS_SEEN_STATE,
  twoWeeksAgo,
} from './entity-sections';

const importantUnreadInput = (since: Date) =>
  soupInputFromQuery(
    defineQueryFilters({
      include: {
        emailSeen: false,
        emailDone: false,
        emailImportance: true,
        emailShared: 'exclude',
        // Without a bound a quiet inbox is searched to its first message.
        emailUpdatedAt: { gte: since.toISOString() },
      },
    }),
    { limit: 50, sort: { method: 'UPDATED_AT' } }
  ).initial;

/**
 * The mail Focus found worth the person's attention. Where Focus is off
 * nothing says what needs a reply, so it is the important unread mail.
 */
export function useMailSection(context: BriefContext): BriefSection {
  const links = useEmailLinksQuery();
  const inboxes = () => (queryReadyGate(links) ? links.data.links : undefined);
  // Mail stops arriving in an inbox whose access has expired.
  const working = () => inboxes()?.filter((link) => !link.needs_reauth) ?? [];
  const connected = createMemo(() => working().length > 0);
  const missesInbox = () => working().length < (inboxes()?.length ?? 0);

  const tabs = useEmailTabAvailability();
  const reads = (availability: ReturnType<typeof tabs>) =>
    connected() && tabs('focus') === availability;

  const focus = useEmailFocusQuery(() => reads('on'));
  const focused: HomeEntities = {
    entities: () => (focus.data ?? []).filter((email) => !email.done),
    status: () => {
      if (focus.data) return 'ready';
      return focus.error ? 'error' : 'loading';
    },
    stale: () => Boolean(focus.data && focus.error),
    hasMore: () => false,
    checkedAt: () => undefined,
    failure: () => focus.error ?? undefined,
    fetching: () => focus.isFetching,
    retry: () =>
      fireAndForget(
        focus.refetch({ requestPolicy: 'network-only' }),
        'daily-brief'
      ),
  };
  const recent = createDay(context, twoWeeksAgo);
  const input = createMemo(() =>
    reads('off') ? importantUnreadInput(recent()) : undefined
  );
  const unread = useHomeEntities(
    input,
    () => (entity) => entity.type === 'email',
    READS_SEEN_STATE
  );

  const list = () => (tabs('focus') === 'off' ? unread : focused);
  const section = entitySection(
    context,
    'mail',
    {
      entities: () => list().entities(),
      status: () => list().status(),
      stale: () => list().stale(),
      hasMore: () => list().hasMore(),
      checkedAt: () => list().checkedAt(),
      failure: () => list().failure(),
      fetching: () => list().fetching(),
      retry: () => list().retry(),
    },
    (entity) =>
      entity.type === 'email'
        ? mailReason({
            needsReply: entity.focus?.needsReply ?? false,
            needsFollowUp: entity.focus?.needsFollowUp ?? false,
            isRead: entity.isRead,
          })
        : undefined
  );

  return {
    source: 'mail',
    get status() {
      if (!inboxes()) {
        return links.isError ? failedStatus(links.error) : 'loading';
      }
      return connected() ? section.status : 'not_connected';
    },
    get items() {
      return section.items;
    },
    get hasMore() {
      return section.hasMore;
    },
    get fetching() {
      return links.isFetching || section.fetching;
    },
    get stale() {
      return section.stale || missesInbox();
    },
    retry: () => {
      if (inboxes()) section.retry();
      if (!inboxes() || missesInbox()) {
        fireAndForget(links.refetch(), 'daily-brief');
      }
    },
  };
}

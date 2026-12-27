import {
  RedirectSplit,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';

/** Contacts live in Chat's list pane; an old link opens them there. */
export const ContactsRouteView = withAuth(() => (
  <RedirectSplit
    to={{
      type: 'component',
      id: 'channels',
      entryMetadata: { search: { channels: { list: ['contacts'] } } },
    }}
    mergeHistory
  />
));

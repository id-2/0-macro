import { useSplitLayout } from '@components/app/split-layout/layout';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { type JSX, type ParentProps, Suspense } from 'solid-js';
import { ContactsSkeleton } from './contacts-view-skeleton';
import {
  type ContactsSource,
  createContactsSource,
} from './queries/contacts-source';
import { ContactsView } from './views/contacts-view';

export interface ContactsRouteViewDeps {
  source?: ContactsSource;
  trackPageView?: (page: string) => void;
  onComposeEmail?: (email: string) => void;
  writeClipboard?: (value: string) => Promise<void>;
  FrameRoot?: (props: ParentProps) => JSX.Element;
  FrameBody?: (props: ParentProps) => JSX.Element;
  SkeletonView?: () => JSX.Element;
}

export function ContactsScreen(props: { deps?: ContactsRouteViewDeps }) {
  const deps = props.deps;
  if (deps?.trackPageView) {
    deps.trackPageView('contacts');
  } else {
    usePageViewTracking('contacts');
  }

  const composeEmail =
    deps?.onComposeEmail ??
    (() => {
      const { openWithSplit } = useSplitLayout();
      return (email: string) => {
        openWithSplit(
          {
            type: 'component',
            id: 'email-compose',
            params: { initialTo: [email] },
          },
          { preferNewSplit: false }
        );
      };
    })();

  const source = deps?.source ?? createContactsSource();
  const FrameRoot = deps?.FrameRoot ?? SplitPanel.Root;
  const FrameBody = deps?.FrameBody ?? SplitPanel.Body;
  const Skeleton = deps?.SkeletonView ?? ContactsSkeleton;

  return (
    <FrameRoot>
      <FrameBody>
        <Suspense fallback={<Skeleton />}>
          <ContactsView
            source={source}
            onComposeEmail={composeEmail}
            writeClipboard={deps?.writeClipboard}
          />
        </Suspense>
      </FrameBody>
    </FrameRoot>
  );
}

export const ContactsRouteView = withAuth(() => <ContactsScreen />);

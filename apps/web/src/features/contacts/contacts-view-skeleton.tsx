import { ViewShell } from '@app/components/view-shell';
import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';

function ContactsSkeletonPanes() {
  return (
    <>
      <ViewSkeleton.Sidebar
        title={t('nav.contacts')}
        createLabel={t('create.new')}
      >
        <ViewSkeleton.Rows label="Loading contacts" class="mt-3" />
      </ViewSkeleton.Sidebar>
      <ViewSkeleton.Main
        title={t('nav.contacts')}
        controls={[1, 1, `+ ${t('create.new')}`]}
      >
        <ViewSkeleton.Rows label="Loading contacts" class="px-2" />
      </ViewSkeleton.Main>
    </>
  );
}

/** Contacts while its route chunk loads. */
export function ContactsViewSkeleton() {
  return (
    <ViewSkeleton.Root
      asidePreferenceKey="contacts"
      main={{ preferredWidth: 520 }}
    >
      <ContactsSkeletonPanes />
    </ViewSkeleton.Root>
  );
}

/** Contacts while initial address-book data loads inside the split panel. */
export function ContactsSkeleton() {
  return (
    <ViewShell.Root
      class="h-full min-h-0"
      asidePreferenceKey="contacts"
      aside={{ preserveDuringResize: false }}
      main={{ preferredWidth: 520 }}
      resizable
    >
      <ContactsSkeletonPanes />
    </ViewShell.Root>
  );
}

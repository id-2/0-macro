import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { SoupListSkeleton } from './soup-list-skeleton';

/** A soup view while its code loads: its header and soup rows, no aside. */
export function SoupViewSkeleton(props: {
  viewId: string;
  title: string;
  searchPlaceholder?: string;
}) {
  return (
    <ViewSkeleton.Root asidePreferenceKey={props.viewId} aside={false}>
      <ViewSkeleton.Main
        title={props.title}
        controls={[1, 1]}
        searchPlaceholder={props.searchPlaceholder}
      >
        <SoupListSkeleton label={t('common.loading')} />
      </ViewSkeleton.Main>
    </ViewSkeleton.Root>
  );
}

export function RecentViewSkeleton() {
  return <SoupViewSkeleton viewId="recent" title={t('nav.recent')} />;
}

export function SearchViewSkeleton() {
  return (
    <SoupViewSkeleton
      viewId="search"
      title={t('searchResults.viewTitle')}
      searchPlaceholder={t('searchResults.viewTitle')}
    />
  );
}

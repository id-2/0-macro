import { interfaceLanguage, t } from '@app/lib/i18n';
import {
  createSearchParams,
  useNavigate,
  useParams,
} from '@app/lib/split-router';
import { useSplitDisplayName } from '@components/app/split-layout/layoutUtils';
import {
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { SplitPanel } from '@components/app/split-panel';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import { Show } from 'solid-js';
import { examplesSearch } from './core/route';
import { createExamplesScreen } from './primitives/examples-screen';
import { ExamplesView } from './views/examples-view';
import { MobileExamplesView } from './views/mobile/examples-view';

/** `/examples/:exampleId?`: example projects by category, read-only. */
export const ExamplesRouteView = withAuth(() => {
  usePageViewTracking('examples');
  const params = useParams<{ exampleId?: string }>();
  const [search, setSearch] = createSearchParams(examplesSearch);
  const navigate = useNavigate();

  const screen = createExamplesScreen(interfaceLanguage, {
    exampleId: () => params.exampleId || undefined,
    search: () => search,
    setSearch,
    go: (path, sectionSearch) =>
      fireAndForget(
        Promise.resolve(
          navigate(path, {
            search: {
              ...sectionSearch,
              [examplesSearch.namespace]: (current) => current,
            },
          })
        ),
        'examples'
      ),
  });
  useSplitDisplayName(() => screen.opened()?.title ?? t('examples.title'));

  return (
    <SplitPanel.Root>
      <SplitPanel.Body>
        <Show
          // ast-grep-ignore: tsx-no-device-composition -- FE-70 view entry: single device switch between ExamplesView and MobileExamplesView.
          when={isTouchDevice()}
          fallback={<ExamplesView screen={screen} />}
        >
          <MobileExamplesView screen={screen} />
        </Show>
      </SplitPanel.Body>
    </SplitPanel.Root>
  );
});

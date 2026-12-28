import { ViewSkeleton } from '@app/components/view-shell/ViewSkeleton';
import { t } from '@app/lib/i18n';
import { NewChatSkeleton } from './components/agents-page-skeleton';

/** Agents while its code loads: the conversations sidebar and a new conversation. */
export function AgentsViewSkeleton() {
  return (
    <ViewSkeleton.Root
      asidePreferenceKey="agents"
      aside={{ min: 224, max: 380, preserveDuringResize: false }}
      main={{ min: 280, preferredWidth: 640 }}
    >
      <ViewSkeleton.Sidebar
        title={t('aiStudio.agents')}
        createLabel={t('aiStudio.create')}
        search
      />
      <ViewSkeleton.Main>
        <div class="agents-scope flex min-h-0 flex-1 flex-col">
          <NewChatSkeleton />
        </div>
      </ViewSkeleton.Main>
    </ViewSkeleton.Root>
  );
}

import { t } from '@app/lib/i18n';
import {
  GithubPullRequestChecksContent,
  SidePanel,
} from '@components/app/side-panel';
import { EntityMetadataRow } from '@components/app/side-panel/EntityMetadata';
import type { GithubPullRequestWithDetails } from '@queries/storage/github-pull-requests';
import { Skeleton } from '@ui/components/Skeleton';
import { Show } from 'solid-js';
import { PrAgentSessionsSection } from './PrAgentSessionsSection';
import { PrLinkedWorkSection } from './PrLinkedWorkSection';

export function PrSidePanelSections(props: {
  enrichment?: GithubPullRequestWithDetails;
  status: 'pending' | 'error' | 'success';
}) {
  return (
    <>
      <SidePanel.Footer>
        <Show
          when={props.enrichment}
          fallback={
            <Skeleton.Section label={t('prPage.loadingDetails')} count={2} />
          }
        >
          {(pr) => (
            <div class="flex flex-col gap-1">
              <Show when={pr().authorLogin}>
                {(author) => (
                  <EntityMetadataRow label={t('prPage.author')}>
                    {author()}
                  </EntityMetadataRow>
                )}
              </Show>
              <EntityMetadataRow label={t('prPage.repository')}>
                {pr().owner}/{pr().repo}
              </EntityMetadataRow>
              <Show when={pr().status}>
                {(status) => (
                  <EntityMetadataRow label={t('prPage.status')}>
                    <span class="capitalize">{status()}</span>
                  </EntityMetadataRow>
                )}
              </Show>
              <Show when={pr().additions != null || pr().deletions != null}>
                <EntityMetadataRow label={t('prPage.changes')}>
                  +{pr().additions ?? 0} / −{pr().deletions ?? 0}
                </EntityMetadataRow>
              </Show>
              <EntityMetadataRow label={t('prPage.pullRequest')}>
                <a
                  href={pr().url}
                  target="_blank"
                  rel="noreferrer"
                  class="block truncate hover:underline"
                >
                  {pr().displayName}
                </a>
              </EntityMetadataRow>
            </div>
          )}
        </Show>
      </SidePanel.Footer>

      <SidePanel.Section id="pr-checks" title={t('prPage.checks')} order={20}>
        <GithubPullRequestChecksContent enrichment={props.enrichment} />
      </SidePanel.Section>

      <PrLinkedWorkSection pullRequest={props.enrichment} />

      <PrAgentSessionsSection
        url={props.enrichment?.url}
        prStatus={props.status}
      />
    </>
  );
}

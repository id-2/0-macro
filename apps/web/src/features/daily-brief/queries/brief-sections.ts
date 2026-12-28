import { type Accessor, mapArray } from 'solid-js';
import type { BriefContext } from '../context/brief-context';
import type { BriefSection, BriefSourceId } from '../core/brief';
import {
  useAgentsSection,
  useCallsSection,
  useChannelsSection,
  useCrmSection,
  useDocumentsSection,
  useProjectsSection,
  useReviewsSection,
  useTasksSection,
} from './entity-sections';
import { useExternalSection } from './external-section';
import { useMailSection } from './mail-section';
import { useMeetingsSection } from './meetings-section';

const SECTIONS: Record<BriefSourceId, (context: BriefContext) => BriefSection> =
  {
    tasks: useTasksSection,
    meetings: useMeetingsSection,
    mail: useMailSection,
    channels: useChannelsSection,
    external: useExternalSection,
    agents: useAgentsSection,
    reviews: useReviewsSection,
    calls: useCallsSection,
    documents: useDocumentsSection,
    projects: useProjectsSection,
    crm: useCrmSection,
  };

/**
 * One section per source, each reading its own data as the person: the server
 * decides what they may see, and one source failing leaves the others alone. A
 * source left out is never read.
 */
export const useBriefSections = (
  context: BriefContext,
  sources: Accessor<readonly BriefSourceId[]>
): Accessor<BriefSection[]> =>
  mapArray(sources, (source) => SECTIONS[source](context));

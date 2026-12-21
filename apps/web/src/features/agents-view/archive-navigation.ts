import type { SplitLocation } from '@app/lib/split-router';
import { defineRoute } from '@app/lib/split-router/routes/define';
import { paneRoute } from '@app/routes/app-route';
import type { SplitContent } from '@components/app/split-layout/layoutManager';
import { z } from 'zod';
import {
  AGENTS_ARCHIVE_PATH,
  AGENTS_WORKSPACE_MOUNT,
  IMPORTED_ARCHIVE_SECTION,
  importedArchiveIdSchema,
  importedArchiveRouteId,
} from './core/route';

export const AGENTS_ARCHIVE_ROUTE_ID = 'view-agents-archive';
export const AGENTS_ARCHIVE_VIEW_ID = 'agents-archive';

export const importedArchiveRoute = defineRoute({
  id: IMPORTED_ARCHIVE_SECTION,
  path: `${AGENTS_ARCHIVE_PATH}/:id`,
  params: z.object({ id: importedArchiveIdSchema }),
  mountKey: AGENTS_WORKSPACE_MOUNT,
  claim: ({ id }) => ({
    namespace: 'component',
    id: importedArchiveRouteId(id),
  }),
});

export function agentsArchiveLocation(): SplitLocation {
  return { route: paneRoute({ id: AGENTS_ARCHIVE_ROUTE_ID, params: {} }) };
}

/** Preserve the shared workspace while giving Archived a durable URL and history entry. */
export function agentsArchiveContent(): SplitContent {
  return {
    type: 'component',
    id: AGENTS_ARCHIVE_VIEW_ID,
    entryMetadata: agentsArchiveLocation(),
  };
}

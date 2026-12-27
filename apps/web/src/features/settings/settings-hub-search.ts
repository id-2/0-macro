import { z } from 'zod';

/**
 * Which hub and sub-tab a settings pane shows, beside the page in its path.
 * It belongs to the pane, so Back, Forward and a reload keep the sub-tab; a
 * plain `?tab=` is dropped when a pane navigates.
 */
export const settingsHubSearch = {
  namespace: 'settings',
  schema: z.object({ hub: z.string(), tab: z.string() }),
  defaults: { hub: '', tab: '' },
};

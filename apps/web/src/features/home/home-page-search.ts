import { z } from 'zod';

export type HomePageId = 'widgets' | 'brief';

/** The page Home shows; `/app/home?s0.homePage.view=brief` opens the brief. */
export const homePageSearch = {
  namespace: 'homePage',
  schema: z.object({ view: z.enum(['widgets', 'brief']) }),
  defaults: { view: 'widgets' as HomePageId },
};

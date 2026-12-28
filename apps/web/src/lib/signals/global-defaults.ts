import { makePersistedState } from '@app/lib/persistence';
import { createSignal } from 'solid-js';
import { z } from 'zod';

/**
 * What the platform owner set for everyone, as `GET /global-defaults` answers.
 * Each part is a starting value or an offer: it never replaces a person's own
 * choice, and hiding a space only takes it out of navigation.
 */
const globalDefaultsSchema = z.object({
  hiddenSpaces: z.array(z.string()).catch([]),
  lightTheme: z.string().nullish(),
  darkTheme: z.string().nullish(),
  unavailableThemes: z.array(z.string()).catch([]),
  chatModel: z.string().nullish(),
});

export type AppGlobalDefaults = z.infer<typeof globalDefaultsSchema>;

const NOTHING_SET: AppGlobalDefaults = {
  hiddenSpaces: [],
  unavailableThemes: [],
};

const STORAGE_KEY = 'rox-global-defaults';

/**
 * The latest answer, kept on the device so a launch paints the owner's theme
 * and menu at once instead of changing them when the request returns.
 */
export const [globalDefaults, setGlobalDefaults] = makePersistedState(
  createSignal<AppGlobalDefaults>(NOTHING_SET),
  {
    storages: {
      restore: () => {
        const stored = localStorage.getItem(STORAGE_KEY);
        if (!stored) return;
        return globalDefaultsSchema.safeParse(JSON.parse(stored)).data;
      },
      write: (value) =>
        localStorage.setItem(STORAGE_KEY, JSON.stringify(value)),
    },
  }
);

/** Home always stays: the app needs a page to open. */
export const isSpaceHidden = (id: string): boolean =>
  id !== 'home' && globalDefaults().hiddenSpaces.includes(id);

/** Whether pickers offer a theme. One already in use keeps working. */
export const isThemeOffered = (id: string): boolean =>
  !globalDefaults().unavailableThemes.includes(id);

import { z } from 'zod';

const area = <T extends z.ZodTypeAny>(value: T) =>
  z.object({
    revision: z.number(),
    changed_at: z.string().nullish(),
    value,
  });

const ids = z.array(z.string()).nullish();

const DEFAULTS_PAGE = z.object({
  areas: z.object({
    spaces: area(z.object({ hidden: ids })),
    plugins: area(z.object({ unavailable: ids })),
    themes: area(
      z.object({
        light: z.string().nullish(),
        dark: z.string().nullish(),
        unavailable: ids,
      })
    ),
    models: area(z.object({ chat: z.string().nullish() })),
    skills: area(z.object({ off: ids, unavailable: ids })),
    home: area(
      z.object({
        widgets: z
          .array(
            z.object({
              id: z.string(),
              enabled: z.boolean(),
              span: z.enum(['1/3', '1/2', '2/3', 'full']),
            })
          )
          .nullish(),
      })
    ),
  }),
  skills: z
    .array(
      z.object({
        id: z.string(),
        slug: z.string(),
        title: z.string(),
        description: z.string(),
        source: z.enum(['owner', 'built_in', 'plugin']),
        chose_on: z.number(),
        chose_off: z.number(),
      })
    )
    .nullish(),
  plugins: z
    .array(
      z.object({
        package_id: z.string(),
        installed: z.number(),
        enabled: z.number(),
      })
    )
    .nullish(),
  generated_at: z.string(),
});

export type DefaultsPage = z.infer<typeof DEFAULTS_PAGE>;
export type DefaultsAreas = DefaultsPage['areas'];
export type SharedSkill = NonNullable<DefaultsPage['skills']>[number];
export type PluginInstalls = NonNullable<DefaultsPage['plugins']>[number];

export const parseDefaults = (page: unknown): DefaultsPage =>
  DEFAULTS_PAGE.parse(page);

/** The most entries the server accepts in one list. */
const MAX_ITEMS = 200;

export type DefaultsDraft =
  | { ok: true; input: Record<string, unknown> }
  | { ok: false; error: string };

const UNCHANGED: DefaultsDraft = {
  ok: false,
  error: 'Измените что-нибудь, чтобы проверить.',
};

const sameIds = (
  before: readonly string[] | null | undefined,
  after: readonly string[]
) => {
  const known = new Set(before);
  return known.size === after.length && after.every((id) => known.has(id));
};

const tooMany = (list: readonly string[]): DefaultsDraft | undefined =>
  list.length > MAX_ITEMS
    ? { ok: false, error: `За раз можно отметить не больше ${MAX_ITEMS}.` }
    : undefined;

export function spacesDraft(
  current: DefaultsAreas['spaces'],
  hidden: readonly string[]
): DefaultsDraft {
  if (sameIds(current.value.hidden, hidden)) return UNCHANGED;
  return {
    ok: true,
    input: {
      action: 'save_spaces',
      expected_revision: current.revision,
      hidden,
    },
  };
}

export function pluginsDraft(
  current: DefaultsAreas['plugins'],
  unavailable: readonly string[]
): DefaultsDraft {
  if (sameIds(current.value.unavailable, unavailable)) return UNCHANGED;
  return (
    tooMany(unavailable) ?? {
      ok: true,
      input: {
        action: 'save_plugins',
        expected_revision: current.revision,
        unavailable,
      },
    }
  );
}

/** Empty `light` or `dark` keeps the theme built into the app. */
export type ThemesForm = {
  light: string;
  dark: string;
  unavailable: readonly string[];
};

export function themesDraft(
  current: DefaultsAreas['themes'],
  form: ThemesForm
): DefaultsDraft {
  const { light, dark, unavailable } = current.value;
  const unchanged =
    (light ?? '') === form.light &&
    (dark ?? '') === form.dark &&
    sameIds(unavailable, form.unavailable);
  if (unchanged) return UNCHANGED;
  if ([form.light, form.dark].some((id) => form.unavailable.includes(id)))
    return {
      ok: false,
      error: 'Начальная тема должна оставаться доступной.',
    };
  return (
    tooMany(form.unavailable) ?? {
      ok: true,
      input: {
        action: 'save_themes',
        expected_revision: current.revision,
        light: form.light || null,
        dark: form.dark || null,
        unavailable: form.unavailable,
      },
    }
  );
}

export function modelsDraft(
  current: DefaultsAreas['models'],
  chat: string
): DefaultsDraft {
  if ((current.value.chat ?? '') === chat) return UNCHANGED;
  return {
    ok: true,
    input: {
      action: 'save_models',
      expected_revision: current.revision,
      chat: chat || null,
    },
  };
}

/** What a person without a choice of their own gets for a shared skill. */
export type SkillState = 'on' | 'off' | 'unavailable';

export function skillState(
  { value }: DefaultsAreas['skills'],
  id: string
): SkillState {
  if (value.unavailable?.includes(id)) return 'unavailable';
  return value.off?.includes(id) ? 'off' : 'on';
}

/** `edits` holds the skills whose state the form changed. */
export function skillsDraft(
  current: DefaultsAreas['skills'],
  edits: Readonly<Record<string, SkillState | undefined>>
): DefaultsDraft {
  const { off, unavailable } = current.value;
  const known = new Set([
    ...(off ?? []),
    ...(unavailable ?? []),
    ...Object.keys(edits),
  ]);
  const inState = (state: SkillState) =>
    [...known].filter((id) => (edits[id] ?? skillState(current, id)) === state);
  const next = { off: inState('off'), unavailable: inState('unavailable') };
  if (sameIds(off, next.off) && sameIds(unavailable, next.unavailable))
    return UNCHANGED;
  return (
    tooMany([...next.off, ...next.unavailable]) ?? {
      ok: true,
      input: {
        action: 'save_skills',
        expected_revision: current.revision,
        ...next,
      },
    }
  );
}

type HomeWidgets = DefaultsAreas['home']['value']['widgets'];

/** No widgets return everyone to the Home built into the app. */
export function homeDraft(
  current: DefaultsAreas['home'],
  widgets: HomeWidgets
): DefaultsDraft {
  const text = (value: HomeWidgets) =>
    JSON.stringify(value?.map(({ id, enabled, span }) => [id, enabled, span]));
  if (text(current.value.widgets) === text(widgets)) return UNCHANGED;
  return {
    ok: true,
    input: {
      action: 'save_home',
      expected_revision: current.revision,
      widgets: widgets ?? null,
    },
  };
}

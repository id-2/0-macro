import { usePreference } from '@app/lib/preferences/use-preference';
import { queryReadyGate } from '@queries/gate';
import { createEffect, createMemo, createSignal, on } from 'solid-js';
import {
  useHomeLayoutsQuery,
  useSavePersonalHomeLayout,
  useSaveTeamHomeLayout,
} from '../queries/home-layouts';
import {
  createDefaultHomeLayout,
  fromLayout,
  HOME_BENTO_PREFS_KEY,
  moveWidgetInList,
  normalizeHomeLayout,
  reorderWidgetList,
  sameWidgets,
  toPlacements,
} from './home-layout';
import type {
  HomeDockPanel,
  HomeLayoutPrefs,
  HomeWidgetConfig,
  HomeWidgetId,
  HomeWidgetSpan,
} from './types';

/** Whose arrangement Home shows. */
export type HomeLayoutSource = 'personal' | 'team' | 'global' | 'builtin';

/**
 * Home's widgets, their order and widths: the person's own arrangement, else
 * their team's, else the installation's, else the built-in one. The browser
 * keeps a copy, so Home opens arranged before the server answers. Arranging
 * works on a draft: `save` keeps it, `cancel` drops it, and leaving Home
 * without saving drops it too.
 */
export function useHomeLayout() {
  const [rawLayout, setRawLayout] = usePreference<HomeLayoutPrefs>(
    HOME_BENTO_PREFS_KEY,
    { default: createDefaultHomeLayout() }
  );
  const layoutsQuery = useHomeLayoutsQuery();
  const savePersonal = useSavePersonalHomeLayout();
  const saveTeam = useSaveTeamHomeLayout();
  const [draft, setDraft] = createSignal<HomeWidgetConfig[]>();

  const layouts = createMemo(() =>
    queryReadyGate(layoutsQuery) ? layoutsQuery.data : undefined
  );
  const source = createMemo<HomeLayoutSource | undefined>(() => {
    const known = layouts();
    if (!known) return undefined;
    if (known.personal) return 'personal';
    if (known.team) return 'team';
    return known.global ? 'global' : 'builtin';
  });
  /** What Home shows a person who has not arranged it themselves. */
  const defaultWidgets = createMemo(() => {
    const shared = layouts()?.team ?? layouts()?.global;
    return shared ? fromLayout(shared) : createDefaultHomeLayout().widgets;
  });

  const kept = createMemo(() => normalizeHomeLayout(rawLayout()));
  const savedWidgets = createMemo(() => {
    const known = layouts();
    if (!known) return kept().widgets;
    return known.personal ? fromLayout(known.personal) : defaultWidgets();
  });

  // The copy follows the server. One the server refused to take over stays
  // marked as this browser's own, for the next read to offer again.
  createEffect(
    on(layouts, (known) => {
      if (known && !known.onlyInThisBrowser)
        setRawLayout((prev) => ({
          ...normalizeHomeLayout(prev),
          widgets: savedWidgets(),
          synced: true,
        }));
    })
  );

  const layout = createMemo<HomeLayoutPrefs>(() => ({
    ...kept(),
    widgets: draft() ?? savedWidgets(),
  }));
  const visibleWidgets = createMemo(() =>
    layout()
      .widgets.filter((w) => w.enabled)
      .sort((a, b) => a.order - b.order)
  );
  const editing = () => draft() !== undefined;

  const edit = (change: (widgets: HomeWidgetConfig[]) => HomeWidgetConfig[]) =>
    setDraft((widgets) => change(widgets ?? savedWidgets()));

  const setWidgetSpan = (id: HomeWidgetId, span: HomeWidgetSpan) =>
    edit((widgets) => widgets.map((w) => (w.id === id ? { ...w, span } : w)));

  const toggleWidget = (id: HomeWidgetId, enabled: boolean) =>
    edit((widgets) =>
      widgets.map((w) => (w.id === id ? { ...w, enabled } : w))
    );

  const reorderWidgets = (sourceId: HomeWidgetId, targetId: HomeWidgetId) =>
    edit((widgets) => reorderWidgetList(widgets, sourceId, targetId));

  const moveWidget = (id: HomeWidgetId, step: -1 | 1) =>
    edit((widgets) => moveWidgetInList(widgets, id, step));

  const toggleDockPanel = (panel: Exclude<HomeDockPanel, 'none'>) => {
    setRawLayout((prev) => {
      const current = normalizeHomeLayout(prev);
      return {
        ...current,
        activeDockPanel: current.activeDockPanel === panel ? 'none' : panel,
      };
    });
  };

  /**
   * Keeps the draft as the person's own arrangement. One equal to the default
   * is not theirs: they go on following the default when it changes. Rejects,
   * with the draft still open, when the server did not take it.
   */
  const save = async () => {
    const widgets = draft();
    if (!widgets) return;
    const known = layouts();
    const follow = known && sameWidgets(widgets, defaultWidgets());
    const alreadyFollowing = follow && !known.personal;
    if (!alreadyFollowing)
      await savePersonal.mutateAsync(follow ? null : toPlacements(widgets));
    setDraft(undefined);
  };

  return {
    layout,
    visibleWidgets,
    editing,
    source,
    startEditing: () => edit((widgets) => widgets),
    save,
    saving: () => savePersonal.isPending,
    cancel: () => setDraft(undefined),
    /** Puts the default arrangement in the draft, still to be saved. */
    resetDraft: () => setDraft(defaultWidgets()),
    setWidgetSpan,
    toggleWidget,
    reorderWidgets,
    moveWidget,
    toggleDockPanel,
    team: {
      canEdit: () => layouts()?.canEditTeam ?? false,
      hasDefault: () => Boolean(layouts()?.team),
      saving: () => saveTeam.isPending,
      /** Makes the arrangement on screen the team's default. */
      save: () => saveTeam.mutateAsync(toPlacements(layout().widgets)),
      clear: () => saveTeam.mutateAsync(null),
    },
  };
}

import { HOME_WIDGET_CATALOG } from '@app/features/home/bento/home-widget-catalog';
import {
  DEFAULT_THEMES,
  ROX_EXTENDED_THEMES,
} from '@app/features/theme/themes';
import { themeFullName } from '@app/features/theme/utils/themeDisplayName';
import { EXTENSION_MANIFESTS } from '@app/lib/extension-host/manifests.generated';
import { t } from '@app/lib/i18n';
import { SIDEBAR_NEXT_NAV_ITEMS } from '@components/app/sidebar-next/nav-items';
import {
  FREE_MODELS,
  MODEL_PRETTYNAME,
  PAID_MODELS,
} from '@core/component/AI/constant';
import {
  channelChoices,
  channelRef,
} from '@core/component/AI/constant/model-channels';

export type Named = { id: string; name: string };

/** Home is left out: the app always needs a page to open. */
export const spaceOptions = (): Named[] =>
  SIDEBAR_NEXT_NAV_ITEMS.filter(({ id }) => id !== 'home').map((item) => ({
    id: item.id,
    name: item.label,
  }));

export type ThemeOption = Named & { mode: 'light' | 'dark' };

export const themeOptions = (): ThemeOption[] =>
  [...DEFAULT_THEMES, ...ROX_EXTENDED_THEMES].map((theme) => ({
    id: theme.id,
    name: themeFullName(theme),
    mode: theme.mode,
  }));

const byName = (a: Named, b: Named) => a.name.localeCompare(b.name);

/** The plugins this build carries, by name. */
export const bundledPlugins = (): Named[] => {
  const names = new Map(
    EXTENSION_MANIFESTS.map(({ id, locales, display }) => {
      const key = `${locales.namespace}.${display.nameKey}`;
      const name = t(key as Parameters<typeof t>[0]);
      return [id, name && name !== key ? name : id];
    })
  );
  return [...names].map(([id, name]) => ({ id, name })).sort(byName);
};

/**
 * What new chats can start on: a family that follows its newest model, or a
 * model outside the families.
 */
export function modelOptions(): Named[] {
  const catalog = PAID_MODELS.map((id) => ({
    id,
    label: String(MODEL_PRETTYNAME[id]),
  }));
  const families = channelChoices(catalog);
  const inFamily = new Set(families.map(({ latest }) => latest.id));
  const plan = (id: string) =>
    FREE_MODELS.some((free) => free === id) ? 'на всех тарифах' : 'на платных';
  return [
    ...catalog
      .filter(({ id }) => !inFamily.has(id))
      .map(({ id, label }) => ({ id, name: `${label}, ${plan(id)}` })),
    ...families.map(({ channel, latest }) => ({
      id: channelRef(channel.id),
      name: `${latest.label} и её новые версии, ${plan(latest.id)}`,
    })),
  ];
}

const nameIn = (options: readonly Named[], id: string) =>
  options.find((option) => option.id === id)?.name;

export const spaceName = (id: string) => nameIn(spaceOptions(), id) ?? id;
export const themeName = (id: string) => nameIn(themeOptions(), id) ?? id;
export const modelName = (id: string) => nameIn(modelOptions(), id) ?? id;

export const widgetName = (id: string) => {
  const widget = HOME_WIDGET_CATALOG.find((entry) => entry.id === id);
  return widget ? t(widget.title) : id;
};

/** The name of a space, theme or plugin whose kind the caller does not know. */
export const anyName = (id: string): string =>
  nameIn(spaceOptions(), id) ??
  nameIn(themeOptions(), id) ??
  nameIn(bundledPlugins(), id) ??
  id;

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  customizableNavItems,
  defaultNavItem,
  moreMenuItems,
  type NavItemGates,
  orderNavItems,
  SIDEBAR_NEXT_NAV_ITEMS,
  visibleNavItems,
} from './nav-items';
import {
  RAIL_EXTENSION_LIMIT,
  railExtensionZone,
  railNavFitCount,
} from './rail-fit';
import { DEFAULT_HIDDEN_IDS, type SidebarPrefs } from './use-sidebar-prefs';

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

const defaultPrefs = (overrides: Partial<SidebarPrefs> = {}): SidebarPrefs => ({
  hidden: new Set(DEFAULT_HIDDEN_IDS),
  order: [],
  position: 'left',
  density: 'C',
  iconSet: 'phosphor',
  ...overrides,
});

const defaultGates = (overrides: Partial<NavItemGates> = {}): NavItemGates => ({
  isHiddenForAll: () => false,
  showCustomers: true,
  showForYou: false,
  showCalls: true,
  showReviews: true,
  showActivity: true,
  showExternal: true,
  prefs: defaultPrefs(),
  ...overrides,
});

it('keeps reminders inside Email instead of offering a separate app', () => {
  const items = visibleNavItems(defaultGates());
  expect(items.some((item) => item.id === 'reminders')).toBe(false);
  expect(items.some((item) => item.id === 'mail')).toBe(true);
});

describe('sidebar visibility preferences', () => {
  it('hides calls and reviews from the rail by default', () => {
    const items = visibleNavItems(defaultGates());

    expect(items.some((item) => item.id === 'calls')).toBe(false);
    expect(items.some((item) => item.id === 'reviews')).toBe(false);
    expect(items.some((item) => item.id === 'home')).toBe(true);
    expect(items.some((item) => item.id === 'tasks')).toBe(true);
  });

  it('puts default-hidden items in the more menu', () => {
    const items = moreMenuItems(defaultGates());

    expect(items.map((item) => item.id)).toEqual([
      'calls',
      'reviews',
      'activity',
      'booking-links',
      'examples',
    ]);
  });

  it('starts Activity in More and keeps it absent when its flag is off', () => {
    expect(
      visibleNavItems(defaultGates()).some((item) => item.id === 'activity')
    ).toBe(false);
    expect(moreMenuItems(defaultGates())).toContainEqual(
      expect.objectContaining({ label: 'Activity', href: '/activity' })
    );

    const gates = defaultGates({
      showActivity: false,
      prefs: defaultPrefs({ hidden: new Set() }),
    });
    for (const items of [
      customizableNavItems(gates),
      visibleNavItems(gates),
      moreMenuItems(gates),
    ]) {
      expect(items.some((item) => item.id === 'activity')).toBe(false);
    }
  });

  it('shows an item on the rail when it is not hidden', () => {
    const items = visibleNavItems(
      defaultGates({
        prefs: defaultPrefs({ hidden: new Set(['reviews']) }),
      })
    );

    expect(items.find((item) => item.id === 'calls')).toMatchObject({
      label: 'Calls',
      href: '/calls',
    });
    expect(items.some((item) => item.id === 'reviews')).toBe(false);
  });

  it('hides Home like any other item and offers it in More', () => {
    const gates = defaultGates({
      prefs: defaultPrefs({ hidden: new Set(['home', 'tasks']) }),
    });

    expect(visibleNavItems(gates).some((item) => item.id === 'home')).toBe(
      false
    );
    expect(moreMenuItems(gates).map((item) => item.id)).toEqual([
      'home',
      'tasks',
    ]);
  });

  it('lists shown and hidden items in the customize menu', () => {
    const items = customizableNavItems(defaultGates());

    expect(items.some((item) => item.id === 'home')).toBe(true);
    expect(items.some((item) => item.id === 'calls')).toBe(true);
    expect(items.some((item) => item.id === 'reviews')).toBe(true);
  });

  it('offers Scheduling for customization and moves it between More and the rail', () => {
    expect(
      customizableNavItems(defaultGates()).find(
        (item) => item.id === 'booking-links'
      )
    ).toMatchObject({
      label: 'Scheduling',
      href: '/scheduling',
    });
    expect(
      visibleNavItems(defaultGates()).some(
        (item) => item.id === 'booking-links'
      )
    ).toBe(false);
    const gates = defaultGates({
      prefs: defaultPrefs({
        hidden: new Set(['calls', 'reviews']),
        order: ['booking-links', 'tasks'],
      }),
    });
    expect(
      visibleNavItems(gates)
        .map((item) => item.id)
        .slice(0, 3)
    ).toEqual(['home', 'booking-links', 'tasks']);
    expect(
      moreMenuItems(gates).some((item) => item.id === 'booking-links')
    ).toBe(false);
  });
});

describe('External', () => {
  it('shows External on the rail when WhatsApp linking is enabled', () => {
    expect(
      visibleNavItems(defaultGates()).some((item) => item.id === 'external')
    ).toBe(true);
  });

  it('keeps External absent everywhere when its feature flag is off', () => {
    for (const hidden of [new Set<string>(), new Set(['external'])]) {
      const gates = defaultGates({
        showExternal: false,
        prefs: defaultPrefs({ hidden }),
      });
      for (const items of [
        customizableNavItems(gates),
        visibleNavItems(gates),
        moreMenuItems(gates),
      ]) {
        expect(items.some((item) => item.id === 'external')).toBe(false);
      }
    }
  });
});

describe('orderNavItems', () => {
  it('puts Home where the person put it, with For you under it', () => {
    const ordered = orderNavItems(SIDEBAR_NEXT_NAV_ITEMS, [
      'tasks',
      'mail',
      'home',
      'documents',
    ]);

    expect(ordered.map((item) => item.id).slice(0, 5)).toEqual([
      'tasks',
      'mail',
      'home',
      'for-you',
      'documents',
    ]);
  });

  it('keeps Home first in an order without it, and For you where the person put it', () => {
    const ordered = orderNavItems(SIDEBAR_NEXT_NAV_ITEMS, ['tasks', 'for-you']);

    expect(ordered.map((item) => item.id).slice(0, 3)).toEqual([
      'home',
      'tasks',
      'for-you',
    ]);
  });
});

it('lists For you only when suggestions are on', () => {
  const hidden = visibleNavItems(defaultGates());
  const shown = visibleNavItems(defaultGates({ showForYou: true }));

  expect(hidden.some((item) => item.id === 'for-you')).toBe(false);
  expect(shown.map((item) => item.id).slice(0, 2)).toEqual(['home', 'for-you']);
});

describe('Passwords on the rail', () => {
  it('sits between Calendar and Extensions in a new profile', () => {
    const ids = visibleNavItems(defaultGates()).map((item) => item.id);
    expect(
      ids.slice(ids.indexOf('calendar'), ids.indexOf('calendar') + 3)
    ).toEqual(['calendar', 'passwords', 'extensions']);
  });

  it('stays on the rail when every feature gate is off', () => {
    const ids = visibleNavItems(
      defaultGates({
        showForYou: false,
        showCalls: false,
        showReviews: false,
        showActivity: false,
        showExternal: false,
      })
    ).map((item) => item.id);
    expect(ids).toContain('passwords');
  });

  it('appears on the rail of a profile whose saved order predates it', () => {
    const gates = defaultGates({
      prefs: defaultPrefs({
        order: ['home', 'agents', 'mail', 'calendar', 'tasks', 'documents'],
      }),
    });
    expect(
      visibleNavItems(gates)
        .map((item) => item.id)
        .slice(0, 7)
    ).toEqual([
      'home',
      'agents',
      'mail',
      'calendar',
      'passwords',
      'tasks',
      'documents',
    ]);
  });

  it('follows the ordered items when a saved order has no Calendar', () => {
    const gates = defaultGates({
      prefs: defaultPrefs({ order: ['home', 'tasks', 'mail'] }),
    });
    const ids = visibleNavItems(gates).map((item) => item.id);
    expect(ids.slice(0, 3)).toEqual(['home', 'tasks', 'mail']);
    expect(ids).toContain('passwords');
  });

  it('stays off the rail once the user hid it, and stays in More and Customize', () => {
    const gates = defaultGates({
      prefs: defaultPrefs({
        hidden: new Set([...DEFAULT_HIDDEN_IDS, 'passwords']),
      }),
    });
    expect(visibleNavItems(gates).map((item) => item.id)).not.toContain(
      'passwords'
    );
    expect(moreMenuItems(gates)).toContainEqual(
      expect.objectContaining({ id: 'passwords', href: '/passwords' })
    );
    expect(customizableNavItems(gates).map((item) => item.id)).toContain(
      'passwords'
    );
  });

  it('joins a saved order right after Calendar and keeps every other position', () => {
    const order = ['home', 'agents', 'mail', 'calendar', 'tasks', 'documents'];
    const ids = orderNavItems(SIDEBAR_NEXT_NAV_ITEMS, order).map(
      (item) => item.id
    );
    // For you keeps its place under Home in an order saved before it existed.
    expect(ids.slice(0, 8)).toEqual([
      'home',
      'for-you',
      'agents',
      'mail',
      'calendar',
      'passwords',
      'tasks',
      'documents',
    ]);
  });

  it('keeps a saved position the user chose for it', () => {
    const order = ['home', 'passwords', 'mail', 'calendar', 'agents'];
    const ids = orderNavItems(SIDEBAR_NEXT_NAV_ITEMS, order).map(
      (item) => item.id
    );
    expect(ids.filter((id) => id !== 'for-you').slice(0, 5)).toEqual(order);
  });
});

it('omits CRM from the rail, More, and customization for a denied member', () => {
  for (const hidden of [new Set<string>(), new Set(['companies'])]) {
    const gates = defaultGates({
      showCustomers: false,
      prefs: defaultPrefs({ hidden }),
    });
    for (const items of [
      visibleNavItems(gates),
      moreMenuItems(gates),
      customizableNavItems(gates),
    ]) {
      expect(items.some((item) => item.id === 'companies')).toBe(false);
    }
  }
  expect(
    customizableNavItems(defaultGates()).some((item) => item.id === 'companies')
  ).toBe(true);
});

it('exposes Contacts on the rail even when CRM and every feature gate are off', () => {
  const soloGates = defaultGates({
    showCustomers: false,
    showForYou: false,
    showCalls: false,
    showReviews: false,
    showActivity: false,
    showExternal: false,
  });
  const contacts = visibleNavItems(soloGates).find(
    (item) => item.id === 'contacts'
  );
  expect(contacts).toMatchObject({
    id: 'contacts',
    label: 'Contacts',
    href: '/contacts',
  });
});

describe('railNavFitCount', () => {
  const item = { itemSize: 40, gap: 4 };

  it('counts only whole buttons, never one cut short', () => {
    // 12px padding + 9 buttons (360px) + 8 gaps (32px) = 404px.
    expect(railNavFitCount(404, item)).toBe(9);
    expect(railNavFitCount(403, item)).toBe(8);
    // The navs a 750px and a 700px window left: no sliver of a 10th or 9th.
    expect(railNavFitCount(432, item)).toBe(9);
    expect(railNavFitCount(384, item)).toBe(8);
  });

  it('fits more destinations in a denser rail of the same height', () => {
    expect(railNavFitCount(432, { itemSize: 36, gap: 2 })).toBe(11);
  });

  it('fits nothing when there is no room', () => {
    expect(railNavFitCount(0, item)).toBe(0);
    expect(railNavFitCount(51, item)).toBe(0);
    expect(railNavFitCount(52, item)).toBe(1);
  });
});

describe('the default page', () => {
  const page = (
    prefs: Partial<SidebarPrefs>,
    gates: Partial<NavItemGates> = {}
  ) =>
    defaultNavItem(defaultGates({ ...gates, prefs: defaultPrefs(prefs) })).id;

  it('is Home until the person changes the sidebar', () => {
    expect(page({})).toBe('home');
  });

  it('is the top item shown on the rail', () => {
    expect(page({ order: ['mail', 'home'] })).toBe('mail');
    expect(page({ order: ['calls', 'mail', 'home'] })).toBe('mail');
    expect(page({ hidden: new Set(['home']) })).toBe('notifications');
  });

  it('skips an item the account does not have', () => {
    expect(
      page({ order: ['external', 'tasks', 'home'] }, { showExternal: false })
    ).toBe('tasks');
  });

  it('is Home when every item is hidden', () => {
    const everything = new Set(SIDEBAR_NEXT_NAV_ITEMS.map((item) => item.id));
    expect(page({ hidden: everything, order: ['mail'] })).toBe('home');
  });
});

describe('railExtensionZone', () => {
  const rows = (keys: string[]) => keys.map((key) => ({ key }));

  it('orders by key whatever the registration order', () => {
    const zone = railExtensionZone(rows(['rox.c/p', 'rox.a/p', 'rox.b/p']));
    expect(zone.rail.map((r) => r.key)).toEqual([
      'rox.a/p',
      'rox.b/p',
      'rox.c/p',
    ]);
    expect(zone.overflow).toEqual([]);
  });

  it('keeps four on the rail and moves the rest to the zone overflow', () => {
    const keys = Array.from(
      { length: 11 },
      (_, i) => `rox.p${String(i).padStart(2, '0')}/rail`
    );
    const zone = railExtensionZone(rows([...keys].reverse()));
    expect(RAIL_EXTENSION_LIMIT).toBe(4);
    expect(zone.rail.map((r) => r.key)).toEqual(keys.slice(0, 4));
    expect(zone.overflow.map((r) => r.key)).toEqual(keys.slice(4));
  });
});

describe('spaces the platform owner hid', () => {
  it('leave every menu, also for a person who pinned them', () => {
    const gates = defaultGates({
      isHiddenForAll: (id) => id === 'tasks',
      prefs: defaultPrefs({ order: ['tasks', 'home'] }),
    });
    for (const items of [
      customizableNavItems(gates),
      visibleNavItems(gates),
      moreMenuItems(gates),
    ]) {
      expect(items.some((item) => item.id === 'tasks')).toBe(false);
    }
    expect(visibleNavItems(gates).some((item) => item.id === 'home')).toBe(
      true
    );
  });
});

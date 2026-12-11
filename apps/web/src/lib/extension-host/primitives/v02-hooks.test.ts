import { describe, expect, it } from 'vitest';
import { createSidebarGroupRegistry } from './sidebar-groups';
import {
  createStyleSlotManager,
  isSafeCssTokenValue,
  isValidCssTokenName,
  type StyleTargetSurface,
} from './style-slots';

function fakeSurface(initial: Record<string, string> = {}): {
  surface: StyleTargetSurface;
  props: Map<string, string>;
} {
  const props = new Map<string, string>(Object.entries(initial));
  return {
    props,
    surface: {
      getPropertyValue: (name) => props.get(name) ?? '',
      setProperty: (name, value) => {
        props.set(name, value);
      },
      removeProperty: (name) => {
        props.delete(name);
      },
    },
  };
}

describe('styleSlot reversible CSS-token hook (B07 / B20)', () => {
  it('applies allowlisted tokens and reverts cleanly to exact prior DOM values on disable', () => {
    const { surface, props } = fakeSurface({ '--rox-chat-bg': '#ffffff' });
    const manager = createStyleSlotManager(surface);

    const applied = manager.apply({
      key: 'rox.chat-styling/chat-theme',
      slot: 'chat-surface',
      allowedTokens: ['--rox-chat-bg', '--rox-chat-bubble-radius'],
      tokens: {
        '--rox-chat-bg': '#18181b',
        '--rox-chat-bubble-radius': '14px',
      },
    });

    expect(props.get('--rox-chat-bg')).toBe('#18181b');
    expect(props.get('--rox-chat-bubble-radius')).toBe('14px');
    expect(manager.activeKeys()).toEqual(['rox.chat-styling/chat-theme']);

    // Disable / dispose reverts existing token and removes newly added token.
    applied.dispose();
    expect(props.get('--rox-chat-bg')).toBe('#ffffff');
    expect(props.has('--rox-chat-bubble-radius')).toBe(false);
    expect(manager.activeKeys()).toEqual([]);
  });

  it('rejects non-allowlisted CSS tokens and CSS injection payloads without mutating the DOM', () => {
    const { surface, props } = fakeSurface({ '--rox-chat-bg': '#ffffff' });
    const manager = createStyleSlotManager(surface);

    expect(isValidCssTokenName('--rox-chat-bg')).toBe(true);
    expect(isValidCssTokenName('--rox-ext-accent')).toBe(true);
    expect(isValidCssTokenName('--color-shell-bg')).toBe(false);

    expect(isSafeCssTokenValue('#18181b')).toBe(true);
    expect(isSafeCssTokenValue('url(https://evil.example/a.png)')).toBe(false);
    expect(isSafeCssTokenValue('expression(alert(1))')).toBe(false);
    expect(isSafeCssTokenValue('red; position: fixed')).toBe(false);

    expect(() =>
      manager.apply({
        key: 'acme.evil/bad-token',
        slot: 'chat-surface',
        allowedTokens: ['--rox-chat-bg'],
        tokens: { '--color-shell-bg': 'black' },
      })
    ).toThrow(/Disallowed CSS token/);

    expect(() =>
      manager.apply({
        key: 'acme.evil/bad-value',
        slot: 'chat-surface',
        allowedTokens: ['--rox-chat-bg'],
        tokens: { '--rox-chat-bg': 'url(https://evil.example/x.svg)' },
      })
    ).toThrow(/Unsafe CSS token value/);

    // Original DOM value untouched.
    expect(props.get('--rox-chat-bg')).toBe('#ffffff');
  });
});

describe('sidebarGroup and bulk-action hook (B08 / B16)', () => {
  it('registers groups + bulk actions per target and leaves zero residue on disable', async () => {
    const registry = createSidebarGroupRegistry();
    const bulkExecuted: string[][] = [];

    const unregister = registry.register({
      key: 'rox.conversation-groups/conv-groups',
      packageId: 'rox.conversation-groups',
      target: 'conversations',
      supportsBulkActions: true,
      resolve: (items) => ({
        groups: [
          {
            id: 'pinned',
            label: 'Pinned',
            itemIds: items.map((i) => i.id),
            badgeCount: items.length,
          },
        ],
        bulkActions: [
          {
            id: 'archive-all',
            label: 'Archive selected',
            run: (ids) => {
              bulkExecuted.push([...ids]);
            },
          },
        ],
      }),
    });

    const items = [
      { type: 'agent-session' as const, id: 's1', title: 'Session 1' },
      { type: 'agent-session' as const, id: 's2', title: 'Session 2' },
    ];
    const projected = await registry.resolveFor('conversations', items);
    expect(projected.groups).toHaveLength(1);
    expect(projected.groups[0]?.itemIds).toEqual(['s1', 's2']);
    expect(projected.bulkActions).toHaveLength(1);

    await projected.bulkActions[0]?.run(['s1', 's2']);
    expect(bulkExecuted).toEqual([['s1', 's2']]);

    // Unrelated target sees nothing.
    const tasksProj = await registry.resolveFor('tasks', items);
    expect(tasksProj.groups).toHaveLength(0);

    // Disabling leaves zero groups and zero bulk actions.
    unregister();
    expect(registry.count()).toBe(0);
    const afterDisable = await registry.resolveFor('conversations', items);
    expect(afterDisable.groups).toHaveLength(0);
    expect(afterDisable.bulkActions).toHaveLength(0);
  });
});

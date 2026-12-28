import type { SettingsTab } from '@core/constant/SettingsState';
import { settingsSlugToTab } from '@core/constant/settingsTabsConfig';
import { describe, expect, it } from 'vitest';
import {
  getHubLabel,
  getVisibleSubTabs,
  hubSubTabToLegacyTab,
  hubTabIndexForKey,
  resolveHubTarget,
  resolveSearchResultTarget,
  SETTINGS_HUB_ITEMS,
} from './hub-config';

const ALL_SETTINGS_TABS: SettingsTab[] = [
  'Calendar',
  'Calls',
  'Tasks',
  'Account',
  'Rox Overview',
  'Profile & Privacy',
  'Security & Devices',
  'Drive Storage',
  'Inference Keys',
  'Inference Usage',
  'Team Workspace',
  'Contacts',
  'API Keys',
  'Account Managers',
  'Notifications',
  'Usage',
  'Billing',
  'Subscription',
  'Organization',
  'Appearance',
  'Mobile',
  'AI Memory',
  'Inbox',
  'Shortcuts',
  'Downloads',
  'Native App',
  'Agent',
  'Agents',
  'Routines',
  'Harness',
  'Bots',
  'Team',
  'Team Members',
  'Tags',
  'CRM',
  'Connected',
  'Extensions',
  'Email',
  'GitHub',
  'Admin',
];

describe('Settings Variant C hub config', () => {
  it('exposes exactly 8 flat hubs with hotkeys 1-8', () => {
    expect(SETTINGS_HUB_ITEMS).toHaveLength(8);
    expect(SETTINGS_HUB_ITEMS.map((item) => item.hotkey)).toEqual([
      '1',
      '2',
      '3',
      '4',
      '5',
      '6',
      '7',
      '8',
    ]);
    expect(SETTINGS_HUB_ITEMS.map((item) => item.id)).toEqual([
      'account',
      'appearance',
      'notifications',
      'billing',
      'team',
      'communications',
      'ai',
      'integrations',
    ]);
  });

  it('maps every SettingsTab to a valid hub and subTab', () => {
    for (const tab of ALL_SETTINGS_TABS) {
      const target = resolveHubTarget(tab);
      expect(target.hub).toBeTruthy();
      expect(target.subTab).toBeTruthy();
      if (target.hub !== 'admin') {
        const hub = SETTINGS_HUB_ITEMS.find((item) => item.id === target.hub);
        expect(hub).toBeDefined();
        expect(hub?.subTabs.some((s) => s.id === target.subTab)).toBe(true);
      } else {
        expect(tab).toBe('Admin');
      }
    }
  });

  it('honors valid ?tab= subTab overrides and ignores unknown ones', () => {
    expect(resolveHubTarget('Account', 'apps')).toEqual({
      hub: 'account',
      subTab: 'apps',
    });
    expect(resolveHubTarget('Account', 'nonexistent')).toEqual({
      hub: 'account',
      subTab: 'profile',
    });
    expect(resolveHubTarget('Agents', 'machines')).toEqual({
      hub: 'ai',
      subTab: 'machines',
    });
  });

  it('round-trips hub + subTab back to representative legacy tab', () => {
    expect(hubSubTabToLegacyTab('billing', 'usage')).toBe('Usage');
    expect(hubSubTabToLegacyTab('ai', 'machines')).toBe('Harness');
    expect(hubSubTabToLegacyTab('ai', 'routines')).toBe('Routines');
    expect(hubSubTabToLegacyTab('communications', 'crm')).toBe('CRM');
    expect(hubSubTabToLegacyTab('integrations', 'mcp')).toBe('Agent');
    expect(hubSubTabToLegacyTab('integrations', 'keys')).toBe('API Keys');
    expect(hubSubTabToLegacyTab('integrations', 'bots')).toBe('Bots');
    expect(hubSubTabToLegacyTab('admin', 'debug')).toBe('Admin');
  });

  it('keeps backward-compatible slugs and adds Variant C hub aliases', () => {
    expect(settingsSlugToTab('communications')).toBe('Email');
    expect(settingsSlugToTab('ai')).toBe('Agents');
    expect(settingsSlugToTab('integrations')).toBe('Connected');
    expect(settingsSlugToTab('usage')).toBe('Usage');
    expect(settingsSlugToTab('runtimes')).toBe('Harness');
    expect(settingsSlugToTab('harness')).toBe('Harness');
    expect(settingsSlugToTab('account-managers')).toBe('Account Managers');
    expect(settingsSlugToTab('team-members')).toBe('Team Members');
    expect(settingsSlugToTab('mcp-server')).toBe('Agent');
  });

  it('gates keys on mobile and mcp on native mobile', () => {
    const mobileTabs = getVisibleSubTabs('integrations', {
      isMobile: true,
      isNativeMobile: false,
    }).map((t) => t.id);
    expect(mobileTabs).not.toContain('keys');
    expect(mobileTabs).toContain('mcp');

    const nativeTabs = getVisibleSubTabs('integrations', {
      isMobile: true,
      isNativeMobile: true,
    }).map((t) => t.id);
    expect(nativeTabs).not.toContain('keys');
    expect(nativeTabs).not.toContain('mcp');
  });

  it('returns localized labels for all hubs including admin', () => {
    expect(getHubLabel('ai')).toBeTruthy();
    expect(getHubLabel('admin')).toBeTruthy();
  });

  it('defaults Email to accounts and Team hub to Team Members', () => {
    expect(resolveHubTarget('Email')).toEqual({
      hub: 'communications',
      subTab: 'accounts',
    });
    const teamHub = SETTINGS_HUB_ITEMS.find((item) => item.id === 'team');
    expect(teamHub?.defaultTab).toBe('Team Members');
    expect(teamHub?.defaultSubTab).toBe('members');
  });

  it('routes search results to the exact hub sub-tab holding their target', () => {
    expect(
      resolveSearchResultTarget({ tab: 'Email', target: 'accounts' })
    ).toEqual({ hub: 'communications', subTab: 'accounts' });
    expect(
      resolveSearchResultTarget({ tab: 'Email', target: 'signatures' })
    ).toEqual({ hub: 'communications', subTab: 'mail' });
    expect(
      resolveSearchResultTarget({
        tab: 'Calendar',
        target: 'next-meeting-countdown',
      })
    ).toEqual({ hub: 'appearance', subTab: 'navigation' });
    expect(
      resolveSearchResultTarget({
        tab: 'Notifications',
        target: 'email-digest',
      })
    ).toEqual({ hub: 'notifications', subTab: 'delivery' });
    expect(
      resolveSearchResultTarget({ tab: 'Notifications', target: 'muted-items' })
    ).toEqual({ hub: 'notifications', subTab: 'muted' });
    expect(
      resolveSearchResultTarget({ tab: 'Appearance', target: 'language' })
    ).toEqual({ hub: 'appearance', subTab: 'language' });
    expect(
      resolveSearchResultTarget({ tab: 'Billing', target: 'ai-usage' })
    ).toEqual({ hub: 'billing', subTab: 'usage' });
    expect(
      resolveSearchResultTarget({ tab: 'Harness', target: 'codex-cloud' })
    ).toEqual({ hub: 'ai', subTab: 'providers' });
    expect(
      resolveSearchResultTarget({ tab: 'Team', target: 'rox-feed' })
    ).toEqual({ hub: 'team', subTab: 'feed' });
  });

  it('moves through hub tabs by key and wraps at the ends', () => {
    expect(hubTabIndexForKey('ArrowRight', 0, 5)).toBe(1);
    expect(hubTabIndexForKey('ArrowRight', 4, 5)).toBe(0);
    expect(hubTabIndexForKey('ArrowLeft', 0, 5)).toBe(4);
    expect(hubTabIndexForKey('Home', 3, 5)).toBe(0);
    expect(hubTabIndexForKey('End', 0, 5)).toBe(4);
    expect(hubTabIndexForKey('Enter', 0, 5)).toBeUndefined();
  });

  it('hides account apps tab when neither Downloads nor Native App tab is available', () => {
    const tabs = getVisibleSubTabs('account', { hasApps: false }).map(
      (tab) => tab.id
    );
    expect(tabs).not.toContain('apps');
    expect(tabs).toEqual([
      'overview',
      'profile',
      'privacy',
      'security',
      'storage',
    ]);
  });
});

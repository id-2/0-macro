import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  compareRegistries,
  defaultNote,
  describeRegistry,
  KEYS_AT_V2_BASE,
  readerSources,
  readRegistry,
  registryProblems,
  totals,
  unreadFlags,
} from './feature-flag-ledger';

const REGISTRY = readFileSync(
  fileURLToPath(
    new URL('../src/lib/core/constant/featureFlags.ts', import.meta.url)
  ),
  'utf8'
);

// Enough of the registry header for `readRegistry` to treat a flag without a
// default as on, and a remote one as reading `<key>-v2`.
const WITH_KINDS = `type RemoteFlag = { fallback: boolean };
export const PRODUCT_KEY_SUFFIX = '-v2';
export function remoteReadKey() {}
`;

// The same header before the v2 rule: a product capability read its own key.
const V1_KINDS = 'type RemoteFlag = { fallback: boolean };\n';

/** The registry at `V2_BASE_REF`, or undefined when this clone lacks it. */
function registryAtV2Base(): string | undefined {
  try {
    return execFileSync(
      'git',
      ['show', '6d6de5ef:apps/web/src/lib/core/constant/featureFlags.ts'],
      { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }
    );
  } catch {
    return undefined;
  }
}

describe('the feature flag registry', () => {
  const registry = readRegistry(REGISTRY);

  it('classifies every flag', () => {
    expect(registryProblems(registry)).toEqual([]);
  });

  // A flag with a kind stays off for everyone. Adding one is a decision to
  // hold a capability back, so the whole list is spelled out here.
  it('keeps only these switches off', () => {
    const switches = registry.flags
      .filter((flag) => flag.kind !== undefined)
      .map((flag) => `${flag.kind}: ${flag.name}`)
      .sort();

    expect(switches).toEqual([
      'blocked: ENABLE_MARKDOWN_AI_GENERATE',
      'blocked: ENABLE_PR_DISCUSSION_INPUT',
      'blocked: ENABLE_SCRIPTING',
      'blocked: enableArtifacts',
      'blocked: enableCalendarSearchUi',
      'blocked: enableCrmMultiInbox',
      'blocked: enableCrmRecordDeletion',
      'blocked: enableCustomTaskStatuses',
      'blocked: enableEmailFocus',
      'blocked: enableEmailLabelManagement',
      'blocked: enableEntityPropertyColumns',
      'blocked: enableNavigationUnreadCounts',
      'blocked: enableRoutineSuggestions',
      'blocked: enableSuggestions',
      'blocked: enableTaskColumns',
      'diagnostic: ENABLE_TTFT',
      'diagnostic: enableDevtools',
      'stop: disableAutoUpdateUi',
      'stop: disableBrowserTursoCache',
      'stop: disableCrmContactSearch',
      'transport: ENABLE_BEARER_TOKEN_AUTH',
      'transport: ENABLE_MARKDOWN_SEARCH_TEXT',
      'transport: ENABLE_NEW_DOCUMENT_BLOCKS',
      'transport: enableAgentPermissions',
      'transport: enableFirstPromptOnCreate',
      'transport: enableGraphqlCalendar',
      'transport: syncViaGateway',
      'variant: ENABLE_CLIENT_EMAIL_SIGNAL_FILTER',
      'variant: UNIFIED_CHANNEL_INPUT',
      'variant: enableCarouselCreateMenu',
      'variant: enableChannelThreadsPreview',
      'variant: enableChatSidebarSectionResize',
      'variant: enableDatabaseV2',
      'variant: enableMessageTranslation',
      'variant: showDatabaseSql',
    ]);
  });

  // Flag semantics v2: an old key can hold a partial rollout that answers
  // false to everyone outside it, so no product capability reads one.
  it('reads <key>-v2 for every remote product capability and the key itself for a switch', () => {
    const remote = registry.flags.filter((flag) => flag.key !== undefined);
    expect(remote.length).toBeGreaterThan(0);
    for (const flag of remote) {
      if (flag.kind === undefined) {
        expect(flag.readKey).toBe(`${flag.key}-v2`);
        expect(KEYS_AT_V2_BASE).not.toContain(flag.readKey);
      } else {
        expect(flag.readKey).toBe(flag.key);
      }
    }
  });

  it('lists every key the registry held at the v2 base', () => {
    const base = registryAtV2Base();
    if (base === undefined) return;
    const keys = readRegistry(base).flags.flatMap((flag) =>
      flag.key ? [flag.key] : []
    );
    expect([...KEYS_AT_V2_BASE].sort()).toEqual(keys.sort());
  });
});

describe('the v2 naming rule', () => {
  it('fails a product capability that still reads a key PostHog held', () => {
    const registry = readRegistry(`${V1_KINDS}
export const enableGantt = defineFlag({ key: 'enable-gantt' });
// Selects the sync socket.
export const syncViaGateway = defineFlag({ key: 'sync-via-gateway', kind: 'transport' });
`);

    expect(registry.flags.map((flag) => flag.readKey)).toEqual([
      'enable-gantt',
      'sync-via-gateway',
    ]);
    expect(registryProblems(registry)).toEqual([
      'enableGantt reads enable-gantt, a key PostHog held before the v2 rule: a partial rollout there keeps it off',
    ]);
  });

  it('fails against the keys of the --base registry too', () => {
    const registry = readRegistry(`${WITH_KINDS}
export const enableThing = defineFlag({ key: 'enable-thing' });
`);

    expect(registryProblems(registry)).toEqual([]);
    expect(registryProblems(registry, ['enable-thing-v2'])).toEqual([
      'enableThing reads enable-thing-v2, a key PostHog held before the v2 rule: a partial rollout there keeps it off',
    ]);
  });

  it('appends -v2 to a key that already ends in a version', () => {
    const registry = readRegistry(`${WITH_KINDS}
export const enableVault = defineFlag({ key: 'enable-vault-v1' });
`);

    expect(registry.flags[0]?.readKey).toBe('enable-vault-v1-v2');
  });

  it('marks the old key of a product capability and of a removed flag archivable', () => {
    const base = readRegistry(`${V1_KINDS}
export const enableGantt = defineFlag({ key: 'enable-gantt' });
export const enableCrm = defineFlag({ key: 'enable-crm' });
// Selects the sync socket.
export const syncViaGateway = defineFlag({ key: 'sync-via-gateway', kind: 'transport' });
`);
    const head = readRegistry(`${WITH_KINDS}
export const enableGantt = defineFlag({ key: 'enable-gantt' });
// Selects the sync socket.
export const syncViaGateway = defineFlag({ key: 'sync-via-gateway', kind: 'transport' });
export const ENABLE_EMAIL = defineFlag({ env: 'ENABLE_EMAIL', default: true }).enabled;
`);

    const columns = (rows: ReturnType<typeof describeRegistry>) =>
      rows.map((row) => [row.name, row.readKey, row.archivable]);
    expect(columns(compareRegistries(base, head))).toEqual([
      ['enableGantt', 'enable-gantt-v2', 'enable-gantt'],
      ['syncViaGateway', 'sync-via-gateway', undefined],
      ['ENABLE_EMAIL', undefined, undefined],
      ['enableCrm', undefined, 'enable-crm'],
    ]);
    expect(columns(describeRegistry(head))).toEqual([
      ['enableGantt', 'enable-gantt-v2', 'enable-gantt'],
      ['syncViaGateway', 'sync-via-gateway', undefined],
      ['ENABLE_EMAIL', undefined, undefined],
    ]);
  });
});

describe('readRegistry', () => {
  it('reads remote and env-only flags, with the comment above each', () => {
    const registry = readRegistry(`${WITH_KINDS}
/** Reminders on tasks. */
export const enableReminders = defineFlag({
  key: 'enable-reminders',
  env: 'ENABLE_REMINDERS',
});

// Shows time to first token.
export const ENABLE_TTFT = defineFlag({
  env: 'ENABLE_TTFT',
  default: DEV_MODE_ENV,
  kind: 'diagnostic',
}).enabled;
`);

    expect(registry.problems).toEqual([]);
    expect(registry.flags).toEqual([
      {
        name: 'enableReminders',
        line: 6,
        key: 'enable-reminders',
        readKey: 'enable-reminders-v2',
        env: 'ENABLE_REMINDERS',
        comment: 'Reminders on tasks.',
        production: true,
      },
      {
        name: 'ENABLE_TTFT',
        line: 12,
        env: 'ENABLE_TTFT',
        default: 'DEV_MODE_ENV',
        kind: 'diagnostic',
        comment: 'Shows time to first token.',
        production: false,
      },
    ]);
    expect(registryProblems(registry)).toEqual([]);
  });

  it('treats a flag without a default as off before flags had kinds', () => {
    const registry = readRegistry(`
export const enableGantt = defineFlag({ key: 'enable-gantt', default: onInDev });
export const enableCrm = defineFlag({ key: 'enable-crm' });
export const localOnly = defineFlag({ key: 'local', default: LOCAL_ONLY || undefined });
export const ENABLE_EMAIL = defineFlag({ env: 'ENABLE_EMAIL', default: true }).enabled;
`);

    expect(
      registry.flags.map((flag) => [flag.name, flag.production])
    ).toEqual([
      ['enableGantt', false],
      ['enableCrm', false],
      ['localOnly', false],
      ['ENABLE_EMAIL', true],
    ]);
  });

  it('reports a product capability that is off', () => {
    const registry = readRegistry(`${WITH_KINDS}
export const ENABLE_NEW_THING = defineFlag({
  env: 'ENABLE_NEW_THING',
  default: DEV_MODE_ENV,
}).enabled;
`);

    expect(registryProblems(registry)).toEqual([
      'ENABLE_NEW_THING is a product capability that is off',
    ]);
  });

  it('reports a switch with no comment or an unknown kind', () => {
    const registry = readRegistry(`${WITH_KINDS}
export const silent = defineFlag({ key: 'silent', kind: 'variant' });

// Says what it switches.
export const odd = defineFlag({ key: 'odd', kind: 'later' });
`);

    expect(registryProblems(registry)).toEqual([
      'silent is a switch with no comment above it',
      'odd has unknown kind later',
    ]);
  });

  it('reports flags it cannot read', () => {
    const registry = readRegistry(`${WITH_KINDS}
const KEY = 'computed';
export const computed = defineFlag({ key: KEY });
const hidden = defineFlag({ key: 'hidden' });
export const dynamic = defineFlag({ key: 'dynamic', default: someCondition() });
export function later() {
  return defineFlag({ key: 'later' });
}
export const twin = defineFlag({ key: 'dynamic', env: 'TWIN' });
export const twinEnv = defineFlag({ key: 'twin-env', env: 'TWIN' });
`);

    expect(registryProblems(registry)).toEqual([
      'computed.key (line 6) is no literal',
      'hidden (line 7) is not exported',
      'line 10: defineFlag is not a top-level constant',
      'dynamic has a default this script cannot evaluate',
      'dynamic is a remote product capability with a default, so PostHog cannot switch it off',
      'PostHog key dynamic is defined twice',
      'PostHog key dynamic-v2 is read by two flags',
      'env name TWIN is defined twice',
    ]);
  });

  it('reports a remote product capability that a default takes from PostHog', () => {
    const registry = readRegistry(`${WITH_KINDS}
export const enableCalls = defineFlag({ key: 'enable-calls', default: true });
export const ENABLE_EMAIL = defineFlag({ env: 'ENABLE_EMAIL', default: true }).enabled;
// Reads calls from the new index.
export const callsViaIndex = defineFlag({ key: 'calls-via-index', default: DEV_MODE_ENV || undefined, kind: 'transport' });
`);

    expect(registryProblems(registry)).toEqual([
      'enableCalls is a remote product capability with a default, so PostHog cannot switch it off',
    ]);
  });
});

describe('unreadFlags', () => {
  const registry = readRegistry(`${WITH_KINDS}
export const enableGantt = defineFlag({ key: 'enable-gantt' });
export const enableCrm = defineFlag({ key: 'enable-crm', env: 'ENABLE_CRM' });
export const enableCrmLists = defineFlag({ key: 'enable-crm-lists' });
export const ENABLE_CANVAS_TEXT = defineFlag({ env: 'ENABLE_CANVAS_TEXT', default: true }).enabled;
// Emergency stop for the update prompt.
export const disableAutoUpdateUi = defineFlag({ key: 'disable-auto-update-ui', kind: 'stop' });
export function isAutoUpdateUiEnabled() {
  return !isFeatureEnabled(disableAutoUpdateUi);
}
`);

  it('lists the flags no source names', () => {
    const sources = [
      "import { enableGantt } from '@core/constant/featureFlags';\nuseFeatureFlag(enableGantt);",
      "import { enableCrmLists } from '@core/constant/featureFlags';\nisFeatureEnabled(enableCrmLists);",
    ];

    expect(unreadFlags(registry, sources)).toEqual([
      'enableCrm',
      'ENABLE_CANVAS_TEXT',
    ]);
  });

  it('counts a read by the registry itself, but not the definition', () => {
    expect(unreadFlags(registry, [])).toEqual([
      'enableGantt',
      'enableCrm',
      'enableCrmLists',
      'ENABLE_CANVAS_TEXT',
    ]);
  });
});

describe('readerSources', () => {
  it('reads the sources that import the registry and leaves tests out', () => {
    const sources = readerSources(
      fileURLToPath(new URL('.', import.meta.url))
    );

    expect(
      sources.some((source) => source.includes('export function readRegistry'))
    ).toBe(true);
    expect(
      sources.some((source) => source.includes("describe('readerSources'"))
    ).toBe(false);
  });
});

describe('compareRegistries', () => {
  it('labels every flag by what changed since the base', () => {
    const base = readRegistry(`
export const enableGantt = defineFlag({ key: 'enable-gantt', default: onInDev });
export const ENABLE_EMAIL = defineFlag({ env: 'ENABLE_EMAIL', default: true }).enabled;
export const enablePasswords = defineFlag({ key: 'enable-passwords-v1' });
export const syncViaGateway = defineFlag({ key: 'sync-via-gateway' });
export const ENABLE_SCRIPTING = defineFlag({ env: 'ENABLE_SCRIPTING', default: false }).enabled;
`);
    const head = readRegistry(`${WITH_KINDS}
export const enableGantt = defineFlag({ key: 'enable-gantt' });
export const ENABLE_EMAIL = defineFlag({ env: 'ENABLE_EMAIL', default: true }).enabled;
// Selects the sync socket.
export const syncViaGateway = defineFlag({ key: 'sync-via-gateway', kind: 'transport' });
// Blocked: handler leak.
export const ENABLE_SCRIPTING = defineFlag({ env: 'ENABLE_SCRIPTING', default: false, kind: 'blocked' }).enabled;
export const enableNewThing = defineFlag({ key: 'enable-new-thing' });
`);

    const rows = compareRegistries(base, head);

    expect(rows.map((row) => [row.name, row.label])).toEqual([
      ['enableGantt', 'turned on'],
      ['ENABLE_EMAIL', 'already on'],
      ['syncViaGateway', 'switch'],
      ['ENABLE_SCRIPTING', 'blocked'],
      ['enableNewThing', 'turned on'],
      ['enablePasswords', 'gate removed'],
    ]);
    expect(totals(rows)).toEqual({
      'turned on': 2,
      'already on': 1,
      'gate removed': 1,
      switch: 1,
      blocked: 1,
    });
  });

  it('notes the build-dependent default a switch has or lost', () => {
    const base = readRegistry(`
export const ENABLE_TTFT = defineFlag({ env: 'ENABLE_TTFT', default: DEV_MODE_ENV }).enabled;
export const ENABLE_SEARCH_TEXT = defineFlag({ env: 'ENABLE_SEARCH_TEXT', default: DEV_MODE_ENV }).enabled;
export const enableGantt = defineFlag({ key: 'enable-gantt', default: onInDev });
export const ENABLE_SCRIPTING = defineFlag({ env: 'ENABLE_SCRIPTING', default: false }).enabled;
`);
    const head = readRegistry(`${WITH_KINDS}
// Shows time to first token.
export const ENABLE_TTFT = defineFlag({ env: 'ENABLE_TTFT', default: DEV_MODE_ENV, kind: 'diagnostic' }).enabled;
// Changes the sync format.
export const ENABLE_SEARCH_TEXT = defineFlag({ env: 'ENABLE_SEARCH_TEXT', default: false, kind: 'transport' }).enabled;
export const enableGantt = defineFlag({ key: 'enable-gantt' });
// Blocked: handler leak.
export const ENABLE_SCRIPTING = defineFlag({ env: 'ENABLE_SCRIPTING', default: false, kind: 'blocked' }).enabled;
`);

    expect(
      compareRegistries(base, head).map((row) => [row.name, defaultNote(row)])
    ).toEqual([
      ['ENABLE_TTFT', 'default DEV_MODE_ENV'],
      ['ENABLE_SEARCH_TEXT', 'default was DEV_MODE_ENV'],
      ['enableGantt', undefined],
      ['ENABLE_SCRIPTING', undefined],
    ]);
  });
});

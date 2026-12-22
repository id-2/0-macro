// @rox-one/extension-sdk/testing, v0.1. An in-memory host for package unit
// tests under vitest. It registers contributions from the manifest the way the
// web and server hosts do, checks capabilities before every host call and tool
// run, and counts registrations so a test can assert that disable leaves zero.
// It does not validate the manifest: crates/extension_manifest is the validator.

import type {
  CallError,
  CallErrorCode,
  Capability,
  Contribution,
  ContributionKind,
  ExtensionManifest,
  ExtensionModule,
  Handler,
  Host,
  HostData,
  HostEvent,
  ModuleSide,
  ObjectRef,
  ObjectType,
  RegistrationCounts,
  SettingValue,
  SlotId,
  SlotProps,
  SlotPropsMap,
} from './index';

export type { ExtensionManifest, Host } from './index';

export interface TestHostOptions {
  manifest: ExtensionManifest;
  /**
   * Combined module (legacy/single-module tests) or web module when `side: "web"`.
   * Prefer `webModule` / `serverModule` when testing a package that has both sides.
   */
  module?: ExtensionModule;
  /** Web-side module (`panel`, `objectAction`, `command`, `settingsPage`, component `chatCard`, web `eventHandler`). */
  webModule?: ExtensionModule;
  /** Server-side module (`agentTool`, `backgroundTask`, `executorAdapter`, server `eventHandler`). */
  serverModule?: ExtensionModule;
  /**
   * Which side's contributions to register. Defaults to:
   * - `"web"` when only `webModule` is supplied
   * - `"server"` when only `serverModule` is supplied
   * - `"all"` when both sides or legacy `module` are supplied
   */
  side?: ModuleSide;
  /** Defaults to every non-optional capability of the manifest. */
  granted?: Capability[];
  /** Parts to enable; defaults to the parts with `enabledByDefault`. */
  parts?: string[];
  settings?: Record<string, SettingValue>;
  /** Fakes for host calls. A call without a fake fails with `host_unavailable`. */
  data?: DataFakes;
  locale?: string;
}

/** Fakes keyed `<group>.<method>`, for example `"tasks.get"`. */
export type DataFakes = Partial<
  Record<DataMethod, (...args: never[]) => unknown>
>;

export type DataMethod = {
  [Group in keyof HostData]: `${Group & string}.${keyof HostData[Group] & string}`;
}[keyof HostData];

/** The capability each host call is checked against. */
export const DATA_CAPABILITIES: Readonly<Record<DataMethod, Capability>> = {
  'tasks.get': 'tasks.read',
  'tasks.list': 'tasks.read',
  'tasks.update': 'tasks.write',
  'sessions.get': 'sessions.read',
  'sessions.list': 'sessions.read',
  'sessions.plan': 'sessions.read',
  'sessions.journal': 'sessions.read',
  'sessions.search': 'sessions.read',
  'sessions.start': 'sessions.start',
  'sessions.fork': 'sessions.start',
  'sessions.import': 'sessions.start',
  'sessions.submit': 'sessions.write',
  'sessions.rename': 'sessions.write',
  'sessions.setTask': 'tasks.write',
  'sessions.share': 'sessions.share',
  'sessions.revokeShare': 'sessions.share',
  'sessions.cost': 'usage.read',
  'documents.read': 'documents.read',
  'documents.write': 'documents.write',
  'memory.read': 'memory.read',
  'memory.write': 'memory.write',
  'attachments.read': 'attachments.read',
  'runtimes.status': 'runtimes.read',
  'connections.call': 'connections.use',
  'connections.manage': 'connections.manage',
  'network.connect': 'network.connect',
  'secrets.use': 'secrets.use',
  'curator.proposeDraft': 'catalog.propose',
  'dictation.transcribe': 'dictation.transcribe',
  'messages.post': 'messages.write',
  'model.complete': 'model.call',
};

export class ExtensionError extends Error implements CallError {
  override readonly name = 'ExtensionError' as const;
  constructor(
    readonly code: CallErrorCode,
    readonly capability?: Capability
  ) {
    super(capability ? `${code}: ${capability}` : code);
  }
}

export interface TestHost {
  readonly state: 'disabled' | 'active';
  activate(): Promise<void>;
  /** Aborts the signal, calls `deactivate`, removes every registration. */
  deactivate(): Promise<void>;
  registrations(): RegistrationCounts;
  runCommand(id: string): Promise<void>;
  runObjectAction(id: string, objects: ObjectRef[]): Promise<void>;
  /** Delivers one event to every subscribed handler; returns how many ran. Repeat a delivery by emitting the same `eventId` again. */
  emit(
    event: Pick<HostEvent, 'name' | 'payload'> & Partial<HostEvent>
  ): Promise<number>;
  callAgentTool(id: string, input: unknown, callId?: string): Promise<unknown>;
  runBackgroundTask(id: string): Promise<void>;
  grant(capability: Capability): void;
  /** Revokes and, when an enabled contribution requires the capability, deactivates. */
  revoke(capability: Capability): Promise<void>;
  /**
   * Calls a `slot` component with the frozen props of its place and returns
   * what it renders. Throws `not_found` for another kind or an inactive host.
   */
  renderSlot<S extends SlotId>(id: string, props: SlotPropsMap[S]): unknown;
  storageSnapshot(): Record<string, unknown>;
  settingsSnapshot(): Record<string, SettingValue>;
  /** Every host call the package made, in order, including refused ones. */
  calls(): { method: string; args: unknown[]; refused?: CallErrorCode }[];
}

const KINDS: ContributionKind[] = [
  'panel',
  'objectAction',
  'command',
  'settingsPage',
  'chatCard',
  'eventHandler',
  'agentTool',
  'backgroundTask',
  'executorAdapter',
  'beforeToolCallAdvisor',
  'styleSlot',
  'sidebarGroup',
  'slot',
  'contentTransform',
  'composerSource',
  'agentSkill',
  'agentInstructions',
  'mcpServer',
  'theme',
  'documentProvider',
];

const _everyKindInTesting: Record<ContributionKind, true> = Object.fromEntries(
  KINDS.map((kind) => [kind, true])
) as Record<ContributionKind, true>;
void _everyKindInTesting;

let nextId = 0;
const freshId = (prefix: string) => `${prefix}-${++nextId}`;

/** Mints a reference the test host recognises. */
export function fixtureRef<T extends ObjectType>(
  type: T,
  title = `${type} fixture`
): ObjectRef<T> {
  return { type, id: freshId(type), title };
}

/** True when a contribution belongs to the web host rather than the server host. */
export function isWebContribution(contribution: Contribution): boolean {
  switch (contribution.kind) {
    case 'panel':
    case 'objectAction':
    case 'command':
    case 'settingsPage':
    case 'chatCard':
    case 'styleSlot':
    case 'sidebarGroup':
    case 'slot':
    case 'contentTransform':
    case 'composerSource':
    case 'theme':
    case 'documentProvider':
      return true;
    case 'eventHandler':
    case 'backgroundTask':
      return contribution.runsOn === 'web';
    case 'agentTool':
    case 'executorAdapter':
    case 'beforeToolCallAdvisor':
    case 'agentSkill':
    case 'agentInstructions':
    case 'mcpServer':
      return false;
  }
}

function resolveSide(options: TestHostOptions): ModuleSide {
  if (options.side) return options.side;
  if (options.webModule && options.serverModule) return 'all';
  if (options.webModule) return 'web';
  if (options.serverModule) return 'server';
  return 'all';
}

export function createTestHost(options: TestHostOptions): TestHost {
  const { manifest } = options;
  const side = resolveSide(options);
  const webModule = options.webModule ?? options.module;
  const serverModule = options.serverModule ?? options.module;
  const lifecycleModules = [
    ...new Set(
      [webModule, serverModule].filter(
        (m): m is ExtensionModule => m !== undefined
      )
    ),
  ];

  const granted = new Set<Capability>(
    options.granted ??
      manifest.permissions.filter((p) => !p.optional).map((p) => p.capability)
  );
  const parts = new Set(
    options.parts ??
      (manifest.parts ?? []).filter((p) => p.enabledByDefault).map((p) => p.id)
  );
  const declaredSettings = new Set((manifest.settings ?? []).map((s) => s.key));
  const settings = new Map<string, SettingValue>(
    Object.entries(options.settings ?? {})
  );
  for (const setting of manifest.settings ?? []) {
    if (!settings.has(setting.key))
      settings.set(setting.key, setting.default as SettingValue);
  }
  const storage = new Map<string, { value: unknown; revision: number }>();
  const log: { method: string; args: unknown[]; refused?: CallErrorCode }[] =
    [];
  const permissionListeners = new Set<() => void>();
  const settingsListeners = new Set<(key: string) => void>();
  let live: Contribution[] = [];
  let controller = new AbortController();
  let state: TestHost['state'] = 'disabled';

  const enabled = (c: Contribution) => {
    if (c.part !== undefined && !parts.has(c.part)) return false;
    if (side === 'web') return isWebContribution(c);
    if (side === 'server') return !isWebContribution(c);
    return true;
  };
  const moduleFor = (c: Contribution): ExtensionModule | undefined =>
    isWebContribution(c) ? webModule : serverModule;
  const handlerOf = (c: Contribution): Handler => {
    const name = 'handler' in c ? c.handler : undefined;
    const mod = moduleFor(c);
    const handler = name === undefined ? undefined : mod?.handlers[name];
    if (handler === undefined) throw new ExtensionError('not_found');
    return handler;
  };
  const find = (kind: ContributionKind, id: string) => {
    if (state !== 'active') throw new ExtensionError('deactivated');
    const found = live.find((c) => c.kind === kind && c.id === id);
    if (found === undefined) throw new ExtensionError('not_found');
    return found;
  };
  const require = (
    method: string,
    capabilities: readonly Capability[],
    args: unknown[]
  ) => {
    const missing = capabilities.find(
      (c) =>
        !granted.has(c) &&
        !(
          method === 'sessions.setTask' &&
          (granted.has('tasks.write') || granted.has('sessions.link'))
        )
    );
    if (missing !== undefined) {
      log.push({ method, args, refused: 'permission_denied' });
      throw new ExtensionError('permission_denied', missing);
    }
    log.push({ method, args });
  };

  const data = {} as Record<
    string,
    Record<string, (...args: unknown[]) => Promise<unknown>>
  >;
  for (const [method, capability] of Object.entries(DATA_CAPABILITIES) as [
    DataMethod,
    Capability,
  ][]) {
    const [group, name] = method.split('.') as [string, string];
    data[group] ??= {};
    data[group][name] = async (...args: unknown[]) => {
      require(method, [capability], args);
      const fake = options.data?.[method] as
        | ((...a: unknown[]) => unknown)
        | undefined;
      if (fake === undefined) throw new ExtensionError('host_unavailable');
      return fake(...args);
    };
  }

  const host = (): Host => ({
    context: {
      packageId: manifest.id,
      version: manifest.version,
      profileId: 'profile-test',
      installId: 'install-test',
      locale: options.locale ?? 'en',
      signal: controller.signal,
    },
    ui: {
      open: async (contributionId) => void find('panel', contributionId),
      toast: (messageKey) =>
        void log.push({ method: 'ui.toast', args: [messageKey] }),
      t: (messageKey) => `${manifest.locales.namespace}.${messageKey}`,
      openBeside: async (target, beside) => {
        if (state !== 'active' || controller.signal.aborted)
          throw new ExtensionError('deactivated');
        log.push({ method: 'ui.openBeside', args: [target, beside] });
      },
    },
    data: data as unknown as HostData,
    storage: {
      get: async (key) => storage.get(key) as never,
      set: async (key, value, opts) => {
        const current = storage.get(key);
        if (
          opts?.ifRevision !== undefined &&
          (current?.revision ?? 0) !== opts.ifRevision
        ) {
          throw new ExtensionError('invalid_input');
        }
        const revision = (current?.revision ?? 0) + 1;
        storage.set(key, { value: structuredClone(value), revision });
        return { revision };
      },
      delete: async (key) => void storage.delete(key),
      list: async (opts) =>
        [...storage.keys()]
          .filter((key) => key.startsWith(opts?.prefix ?? ''))
          .sort()
          .slice(0, opts?.limit),
    },
    permissions: {
      has: (capability) => granted.has(capability),
      onChange: (listener) => {
        permissionListeners.add(listener);
        return () => permissionListeners.delete(listener);
      },
    },
    settings: {
      get: <T extends SettingValue>(key: string) => settings.get(key) as T,
      set: async (key, value) => {
        if (state !== 'active' || controller.signal.aborted)
          throw new ExtensionError('deactivated');
        if (!declaredSettings.has(key))
          throw new ExtensionError('invalid_input');
        settings.set(key, structuredClone(value));
        log.push({ method: 'settings.set', args: [key, value] });
        for (const listener of [...settingsListeners]) listener(key);
      },
      onChange: (listener) => {
        settingsListeners.add(listener);
        return () => settingsListeners.delete(listener);
      },
    },
    log: {
      info: (code) => void log.push({ method: 'log.info', args: [code] }),
      warn: (code) => void log.push({ method: 'log.warn', args: [code] }),
      error: (code) => void log.push({ method: 'log.error', args: [code] }),
    },
  });

  const testHost: TestHost = {
    get state() {
      return state;
    },
    async activate() {
      if (state === 'active') return;
      controller = new AbortController();
      const candidates = manifest.contributions.filter(enabled);
      for (const contribution of candidates) {
        if ('handler' in contribution && contribution.handler !== undefined)
          handlerOf(contribution);
      }
      live = candidates;
      state = 'active';
      try {
        for (const mod of lifecycleModules) {
          await mod.activate?.(host());
        }
      } catch (error) {
        await testHost.deactivate();
        throw error;
      }
    },
    async deactivate() {
      if (state === 'disabled') return;
      controller.abort();
      try {
        for (const mod of lifecycleModules) {
          await mod.deactivate?.(host());
        }
      } finally {
        live = [];
        permissionListeners.clear();
        settingsListeners.clear();
        state = 'disabled';
      }
    },
    registrations() {
      const counts = Object.fromEntries(
        KINDS.map((kind) => [kind, 0])
      ) as Record<ContributionKind, number>;
      for (const contribution of live) counts[contribution.kind] += 1;
      return counts;
    },
    async runCommand(id) {
      await (handlerOf(find('command', id)) as (h: Host) => unknown)(host());
    },
    async runObjectAction(id, objects) {
      await (
        handlerOf(find('objectAction', id)) as (
          h: Host,
          o: ObjectRef[]
        ) => unknown
      )(host(), objects);
    },
    async emit(event) {
      if (state !== 'active') return 0;
      const delivery: HostEvent = {
        eventId: event.eventId ?? freshId('event'),
        occurredAt: event.occurredAt ?? new Date(0).toISOString(),
        ...event,
      };
      let ran = 0;
      for (const contribution of live) {
        if (
          contribution.kind !== 'eventHandler' ||
          !contribution.events.includes(delivery.name)
        )
          continue;
        await (handlerOf(contribution) as (h: Host, e: HostEvent) => unknown)(
          host(),
          delivery
        );
        ran += 1;
      }
      return ran;
    },
    async callAgentTool(id, input, callId = freshId('call')) {
      const tool = find('agentTool', id);
      if (tool.kind !== 'agentTool') throw new ExtensionError('not_found');
      require(`tool.${id}`, tool.requires, [callId]);
      const run = handlerOf(tool) as (
        h: Host,
        c: { callId: string; input: unknown; signal: AbortSignal }
      ) => Promise<unknown>;
      return run(host(), { callId, input, signal: controller.signal });
    },
    async runBackgroundTask(id) {
      const task = find('backgroundTask', id);
      if (task.kind !== 'backgroundTask') throw new ExtensionError('not_found');
      require(`task.${id}`, task.requires, []);
      const run = handlerOf(task) as (
        h: Host,
        r: { runId: string; signal: AbortSignal }
      ) => Promise<void>;
      await run(host(), { runId: freshId('run'), signal: controller.signal });
    },
    grant(capability) {
      granted.add(capability);
      for (const listener of permissionListeners) listener();
    },
    async revoke(capability) {
      granted.delete(capability);
      for (const listener of permissionListeners) listener();
      const needed = live.some(
        (c) =>
          (c.kind === 'agentTool' || c.kind === 'backgroundTask') &&
          c.requires.includes(capability)
      );
      if (needed) await testHost.deactivate();
    },
    renderSlot(id, props) {
      const slot = find('slot', id);
      if (slot.kind !== 'slot') throw new ExtensionError('not_found');
      const render = handlerOf(slot) as (p: SlotProps) => unknown;
      return render({
        host: host(),
        slot: slot.slot,
        props: Object.freeze(structuredClone(props)) as SlotProps['props'],
      });
    },
    storageSnapshot() {
      return Object.fromEntries(
        [...storage].map(([key, entry]) => [key, structuredClone(entry.value)])
      );
    },
    settingsSnapshot() {
      return Object.fromEntries(
        [...settings].map(([key, value]) => [key, structuredClone(value)])
      );
    },
    calls() {
      return log.map((entry) => ({ ...entry, args: [...entry.args] }));
    },
  };
  return testHost;
}

export interface ConformanceCheckResult {
  readonly name: string;
  readonly passed: boolean;
  readonly detail?: string;
}

export interface ConformanceReport {
  readonly passed: boolean;
  readonly packageId: string;
  readonly version: string;
  readonly checks: readonly ConformanceCheckResult[];
}

export interface ConformanceSuiteOptions extends TestHostOptions {
  /** Locale dictionaries keyed by locale code, e.g. `{ en: {...}, ru: {...} }`. */
  readonly locales?: Readonly<Record<string, Readonly<Record<string, string>>>>;
  /** Locales checked for exact key parity; defaults to `manifest.locales.supported`. */
  readonly requiredLocales?: readonly string[];
  /** When true, throws an Error summarizing any failed check. */
  readonly throwOnFailure?: boolean;
}

const PACKAGE_ID_PATTERN = /^[a-z0-9][a-z0-9._-]{1,62}[a-z0-9]$/;
const SEMVER_PATTERN = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;

function isValidRegistrationCount(value: unknown): boolean {
  return (
    typeof value === 'number' &&
    Number.isFinite(value) &&
    Number.isInteger(value) &&
    value >= 0
  );
}

function checkManifestShape(
  manifest: ExtensionManifest
): ConformanceCheckResult {
  const issues: string[] = [];
  if (typeof manifest.manifestVersion !== 'string') {
    issues.push('missing manifestVersion');
  }
  if (
    typeof manifest.id !== 'string' ||
    !PACKAGE_ID_PATTERN.test(manifest.id)
  ) {
    issues.push('invalid id');
  }
  if (
    typeof manifest.version !== 'string' ||
    !SEMVER_PATTERN.test(manifest.version)
  ) {
    issues.push('invalid version');
  }
  if (!manifest.publisher?.id || !manifest.publisher?.name) {
    issues.push('missing publisher id/name');
  }
  if (
    !manifest.display?.nameKey ||
    !manifest.display?.summaryKey ||
    !manifest.display?.descriptionKey
  ) {
    issues.push('missing display keys');
  }
  if (!manifest.compatibility?.rox || !manifest.compatibility?.sdk) {
    issues.push('missing compatibility bounds');
  }
  if (!Array.isArray(manifest.platforms) || manifest.platforms.length === 0) {
    issues.push('missing platforms');
  }
  if (
    !manifest.locales?.namespace ||
    !Array.isArray(manifest.locales?.supported) ||
    manifest.locales.supported.length === 0
  ) {
    issues.push('missing locales config');
  }
  if (!manifest.execution?.kind) {
    issues.push('missing execution kind');
  }
  if (!Array.isArray(manifest.contributions)) {
    issues.push('contributions must be an array');
  } else {
    const seen = new Set<string>();
    for (const c of manifest.contributions) {
      const key = `${c.kind}:${c.id}`;
      if (seen.has(key)) issues.push(`duplicate contribution ${key}`);
      seen.add(key);
    }
  }
  if (!Array.isArray(manifest.permissions)) {
    issues.push('permissions must be an array');
  }
  if (!manifest.license) {
    issues.push('missing license');
  }
  if (!manifest.source?.kind) {
    issues.push('missing source kind');
  }
  return issues.length === 0
    ? { name: 'manifest-shape', passed: true }
    : {
        name: 'manifest-shape',
        passed: false,
        detail: issues.join('; '),
      };
}

function checkLocaleParity(
  manifest: ExtensionManifest,
  locales: ConformanceSuiteOptions['locales'],
  requiredLocales: readonly string[] | undefined
): ConformanceCheckResult {
  const expectedLocales =
    requiredLocales ??
    (manifest.locales?.supported?.length ? manifest.locales.supported : ['en']);
  if (!locales) {
    if (requiredLocales && requiredLocales.length > 0) {
      return {
        name: 'locale-parity',
        passed: false,
        detail: `missing locale dictionaries for: ${requiredLocales.join(', ')}`,
      };
    }
    return {
      name: 'locale-parity',
      passed: true,
      detail: 'no locale maps supplied; skipped parity check',
    };
  }
  const issues: string[] = [];
  const baseCode = expectedLocales.includes('en')
    ? 'en'
    : (expectedLocales[0] ?? 'en');
  const baseDict = locales[baseCode];
  if (!baseDict) {
    return {
      name: 'locale-parity',
      passed: false,
      detail: `missing base locale dictionary: ${baseCode}`,
    };
  }
  const baseKeys = Object.keys(baseDict).sort();
  for (const key of baseKeys) {
    const val = baseDict[key];
    if (typeof val !== 'string' || val.trim().length === 0) {
      issues.push(`${baseCode}.${key} is empty`);
    }
  }
  for (const code of expectedLocales) {
    const dict = locales[code];
    if (!dict) {
      issues.push(`missing locale dictionary: ${code}`);
      continue;
    }
    const keys = Object.keys(dict).sort();
    for (const key of baseKeys) {
      if (!Object.hasOwn(dict, key)) {
        issues.push(`missing key ${code}.${key}`);
      } else {
        const val = dict[key];
        if (typeof val !== 'string' || val.trim().length === 0) {
          issues.push(`${code}.${key} is empty`);
        }
      }
    }
    for (const key of keys) {
      if (!Object.hasOwn(baseDict, key)) {
        issues.push(`extra key ${code}.${key}`);
      }
    }
  }
  return issues.length === 0
    ? { name: 'locale-parity', passed: true }
    : {
        name: 'locale-parity',
        passed: false,
        detail: issues.join('; '),
      };
}

function checkRegistrationsNumeric(
  counts: RegistrationCounts,
  phase: 'active' | 'deactivated'
): string[] {
  const issues: string[] = [];
  for (const kind of KINDS) {
    const value = counts[kind];
    if (!isValidRegistrationCount(value)) {
      issues.push(`${phase} registrations.${kind} is not a valid integer`);
    } else if (phase === 'deactivated' && value !== 0) {
      issues.push(`deactivated registrations.${kind} expected 0, got ${value}`);
    }
  }
  return issues;
}

/**
 * Runs standard conformance checks for an extension package against the
 * in-memory test host: manifest shape, locale key parity, clean
 * activate/deactivate disposal, numeric registration counts (no NaN), and zero
 * unhandled throws across repeated lifecycle transitions.
 */
export async function runConformanceSuite(
  options: ConformanceSuiteOptions
): Promise<ConformanceReport> {
  const checks: ConformanceCheckResult[] = [
    checkManifestShape(options.manifest),
    checkLocaleParity(
      options.manifest,
      options.locales,
      options.requiredLocales
    ),
  ];

  const numericIssues: string[] = [];
  let disposalPassed = true;
  let disposalDetail: string | undefined;
  let throwPassed = true;
  let throwDetail: string | undefined;

  try {
    const testHost = createTestHost(options);
    await testHost.activate();
    if (testHost.state !== 'active') {
      disposalPassed = false;
      disposalDetail = 'host did not transition to active';
    }
    numericIssues.push(
      ...checkRegistrationsNumeric(testHost.registrations(), 'active')
    );
    await testHost.deactivate();
    if (testHost.state !== 'disabled') {
      disposalPassed = false;
      disposalDetail = 'host did not transition to disabled';
    }
    numericIssues.push(
      ...checkRegistrationsNumeric(testHost.registrations(), 'deactivated')
    );
    // Verify idempotent second deactivate and clean reactivate cycle.
    await testHost.deactivate();
    await testHost.activate();
    await testHost.deactivate();
    numericIssues.push(
      ...checkRegistrationsNumeric(testHost.registrations(), 'deactivated')
    );
  } catch (error) {
    throwPassed = false;
    throwDetail = error instanceof Error ? error.message : String(error);
    disposalPassed = false;
    disposalDetail = disposalDetail ?? throwDetail;
  }

  checks.push(
    disposalPassed
      ? { name: 'activate-deactivate-disposal', passed: true }
      : {
          name: 'activate-deactivate-disposal',
          passed: false,
          detail: disposalDetail,
        }
  );
  checks.push(
    numericIssues.length === 0
      ? { name: 'registrations-numeric', passed: true }
      : {
          name: 'registrations-numeric',
          passed: false,
          detail: numericIssues.join('; '),
        }
  );
  checks.push(
    throwPassed
      ? { name: 'no-unhandled-throws', passed: true }
      : {
          name: 'no-unhandled-throws',
          passed: false,
          detail: throwDetail,
        }
  );

  const report: ConformanceReport = {
    passed: checks.every((check) => check.passed),
    packageId: options.manifest.id,
    version: options.manifest.version,
    checks,
  };
  if (options.throwOnFailure && !report.passed) {
    const summary = report.checks
      .filter((check) => !check.passed)
      .map((check) => `${check.name}: ${check.detail ?? 'failed'}`)
      .join(' | ');
    throw new Error(
      `Conformance failed for ${report.packageId}@${report.version}: ${summary}`
    );
  }
  return report;
}

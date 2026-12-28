/**
 * Reads the web feature flag registry and reports how every flag is
 * classified.
 *
 *   bun run flags:ledger                      every flag in this checkout
 *   bun run flags:ledger --json               the same, for an agent to work from
 *   bun run flags:ledger --base origin/main   what changed since a git ref
 *
 * A flag without a `kind` is a product capability and is on by default. A flag
 * with a `kind` is a switch and stays off. "On" here means the value in a
 * production bundle with no `VITE_*` override and no answer from PostHog.
 *
 * With `--base` each flag gets one label: turned on, already on, gate removed
 * (the flag is gone, so nothing gates the capability), switch, or blocked.
 * A switch whose `default` is an expression such as `DEV_MODE_ENV` shows it,
 * because that build has the switch on.
 *
 * Naming rule for PostHog keys (flag semantics v2): a remote product
 * capability (no `kind`) is written with its old `key` and reads
 * `<key>-v2`, derived by `remoteReadKey` in the registry; a key that already
 * ends in a version suffix gets `-v2` appended too. No PostHog project
 * defines a `-v2` key, so the capability resolves to its fallback, on. An
 * operator switches it off by creating `<key>-v2` and serving false. A
 * switch (a flag with a `kind`) reads its `key` unchanged. Every row shows
 * the key the flag reads; the old key of a product capability, and the key
 * of a removed flag, no web flag reads any more and PostHog may archive it
 * once the server no longer reads it either (the server has its own list).
 *
 * Exits 1 when a flag cannot be read, a product capability would be off, a
 * remote product capability has a `default` or reads a key PostHog held
 * before the rule (`KEYS_AT_V2_BASE`, or the `--base` registry), a switch has
 * no comment saying what it switches, or no app source reads a flag.
 */
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
// TypeScript 7 has no compiler API under its own name.
import ts from 'typescript6';

const REGISTRY_IN_SRC = 'lib/core/constant/featureFlags.ts';
const REGISTRY_PATH = `apps/web/src/${REGISTRY_IN_SRC}`;
const SRC_DIR = fileURLToPath(new URL('../src', import.meta.url));
const REGISTRY_FILE = join(SRC_DIR, REGISTRY_IN_SRC);

/** The commit the v2 naming rule starts from. */
export const V2_BASE_REF = '6d6de5ef';

/**
 * Every PostHog key the registry named at `V2_BASE_REF`, from
 * `git show 6d6de5ef:apps/web/src/lib/core/constant/featureFlags.ts`. Kept
 * here because CI clones may not hold that commit. Any of them can carry a
 * partial rollout that answers false, so no product capability may read one.
 */
export const KEYS_AT_V2_BASE: readonly string[] = [
  'desktop-app',
  'disable-auto-update-ui',
  'disable-browser-turso-cache',
  'disable-crm-contact-search',
  'enable-activity-feed',
  'enable-agent-session-activity',
  'enable-agent-teammates',
  'enable-agent-updates',
  'enable-agent-work',
  'enable-ai-editor',
  'enable-calendar-add-shared-event',
  'enable-calendar-guest-invites',
  'enable-calendar-invitation-forward',
  'enable-calendar-search-ui',
  'enable-calendar-team-ooo',
  'enable-calendar-team-sharing',
  'enable-carousel-create-menu',
  'enable-channel-tags',
  'enable-channel-threads-preview',
  'enable-chat-sidebar-section-resize',
  'enable-chat-sidebar-sections',
  'enable-codex-agents',
  'enable-composer-auto-mode',
  'enable-crm-lists',
  'enable-crm-thread-exclusions',
  'enable-crm',
  'enable-cursor-agents',
  'enable-databases',
  'enable-desktop-tabs',
  'enable-docx-editor',
  'enable-email-focus',
  'enable-email-read-receipts',
  'enable-email-signatures',
  'enable-email-wide-search',
  'enable-entity-activity-section',
  'enable-entity-appearance',
  'enable-event-routines',
  'enable-fig-viewer',
  'enable-first-prompt-on-create',
  'enable-forms',
  'enable-gantt',
  'enable-graphql-calendar',
  'enable-history-component',
  'enable-in-app-tours',
  'enable-inbox-notified-sort',
  'enable-macro-computers',
  'enable-microsoft-signup',
  'enable-passwords-v1',
  'enable-pptx-editor',
  'enable-psd-editor',
  'enable-quick-calls',
  'enable-recent-view',
  'enable-reminders',
  'enable-routine-background-drafts',
  'enable-routine-conditions',
  'enable-routine-sharing',
  'enable-routine-starter-templates',
  'enable-routine-suggestions',
  'enable-snippets',
  'enable-soup-filter-persistence',
  'enable-soup-group-by',
  'enable-suggestions',
  'enable-supported-soup-foreign-entities',
  'enable-tag-team-sharing',
  'enable-task-duplicates',
  'enable-task-source-property',
  'enable-tasks-reviews',
  'enable-unified-notifications',
  'enable-universal-input',
  'enable-whatsapp-linked',
  'macro-connect',
  'sync-via-gateway',
];

export const SWITCH_KINDS = [
  'variant',
  'transport',
  'stop',
  'diagnostic',
  'blocked',
] as const;

export type RegistryFlag = {
  name: string;
  line: number;
  /** PostHog key of a remote flag, as written in the registry. */
  key?: string;
  /** PostHog key the flag reads: `<key>-v2` for a product capability. */
  readKey?: string;
  /** Name after `VITE_`. */
  env?: string;
  /** Source text of `default`. */
  default?: string;
  kind?: string;
  /** The comment above the flag, without comment markers. */
  comment: string;
  /** Value in a production bundle with no env override and no PostHog answer. */
  production: boolean | 'unknown';
};

export type Registry = {
  flags: RegistryFlag[];
  problems: string[];
  /** Flags the registry's own code reads, outside their definition. */
  readHere: string[];
};

export const LABELS = [
  'turned on',
  'already on',
  'gate removed',
  'switch',
  'blocked',
] as const;

export type Label = (typeof LABELS)[number];

export type LedgerRow = {
  name: string;
  label: Label;
  key?: string;
  /** PostHog key the flag reads now; absent for a removed flag. */
  readKey?: string;
  /** A key nothing reads any more, which PostHog may archive. */
  archivable?: string;
  kind?: string;
  /** Production value at the base ref; absent for a flag added since. */
  before?: boolean | 'unknown';
  /** Production value now; absent for a removed flag. */
  now?: boolean | 'unknown';
  /** Source text of `default` now. */
  default?: string;
  /** Source text of `default` at the base ref. */
  defaultBefore?: string;
};

type Value = boolean | undefined | 'unknown';

/** What a `default` expression is in a production bundle. */
function productionValue(node: ts.Expression): Value {
  if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
  if (node.kind === ts.SyntaxKind.FalseKeyword) return false;
  if (ts.isParenthesizedExpression(node)) {
    return productionValue(node.expression);
  }
  if (ts.isIdentifier(node)) {
    if (node.text === 'undefined' || node.text === 'onInDev') return undefined;
    if (node.text === 'DEV_MODE_ENV' || node.text === 'LOCAL_ONLY') {
      return false;
    }
    return 'unknown';
  }
  if (
    ts.isPrefixUnaryExpression(node) &&
    node.operator === ts.SyntaxKind.ExclamationToken
  ) {
    const operand = productionValue(node.operand);
    return operand === 'unknown' ? 'unknown' : !operand;
  }
  if (ts.isBinaryExpression(node)) {
    const left = productionValue(node.left);
    if (left === 'unknown') return 'unknown';
    const operator = node.operatorToken.kind;
    if (operator === ts.SyntaxKind.BarBarToken) {
      return left ? left : productionValue(node.right);
    }
    if (operator === ts.SyntaxKind.AmpersandAmpersandToken) {
      return left ? productionValue(node.right) : left;
    }
    if (operator === ts.SyntaxKind.QuestionQuestionToken) {
      return left === undefined ? productionValue(node.right) : left;
    }
    return 'unknown';
  }
  if (node.getText() === 'import.meta.env.DEV') return false;
  return 'unknown';
}

/** The `defineFlag({...})` call behind `defineFlag({...})` or its `.enabled`. */
function defineFlagCall(
  initializer: ts.Expression | undefined
): ts.CallExpression | undefined {
  const inner =
    initializer &&
    ts.isPropertyAccessExpression(initializer) &&
    initializer.name.text === 'enabled'
      ? initializer.expression
      : initializer;
  return inner &&
    ts.isCallExpression(inner) &&
    ts.isIdentifier(inner.expression) &&
    inner.expression.text === 'defineFlag'
    ? inner
    : undefined;
}

function commentAbove(source: string, statement: ts.Node): string {
  const ranges =
    ts.getLeadingCommentRanges(source, statement.getFullStart()) ?? [];
  return ranges
    .map((range) => source.slice(range.pos, range.end))
    .join('\n')
    .split('\n')
    .map((line) => line.replace(/^\s*(?:\/\*\*?|\*\/|\*|\/\/)\s?/, ''))
    .map((line) => line.replace(/\s*\*\/\s*$/, '').trim())
    .filter((line) => line.length > 0)
    .join(' ');
}

function walk(node: ts.Node, visit: (node: ts.Node) => void): void {
  visit(node);
  node.forEachChild((child) => walk(child, visit));
}

/** Every `defineFlag` call in the registry source, with what cannot be read. */
export function readRegistry(source: string): Registry {
  const file = ts.createSourceFile(
    'featureFlags.ts',
    source,
    ts.ScriptTarget.Latest,
    true
  );
  // Before flags had kinds, a flag without a default was off.
  const onWithoutDefault = /\bfallback: boolean\b/.test(source);
  // Before the v2 rule, a product capability read its own key. The suffix is
  // read from the registry, so the two cannot drift.
  const productSuffix = /\bfunction remoteReadKey\b/.test(source)
    ? /\bPRODUCT_KEY_SUFFIX = '([^']+)'/.exec(source)?.[1]
    : undefined;
  const flags: RegistryFlag[] = [];
  const problems: string[] = [];
  const read = new Set<ts.Node>();
  const definedIn = new Map<string, ts.Node>();
  const readHere = new Set<string>();
  const lineOf = (node: ts.Node) =>
    file.getLineAndCharacterOfPosition(node.getStart(file)).line + 1;

  for (const statement of file.statements) {
    if (!ts.isVariableStatement(statement)) continue;
    for (const declaration of statement.declarationList.declarations) {
      const call = defineFlagCall(declaration.initializer);
      if (!call || !ts.isIdentifier(declaration.name)) continue;
      read.add(call);
      const name = declaration.name.text;
      definedIn.set(name, statement);
      const line = lineOf(statement);
      const exported = statement.modifiers?.some(
        (modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword
      );
      if (!exported) problems.push(`${name} (line ${line}) is not exported`);

      const config = call.arguments[0];
      if (!config || !ts.isObjectLiteralExpression(config)) {
        problems.push(`${name} (line ${line}) takes no object literal`);
        continue;
      }
      const flag: RegistryFlag = {
        name,
        line,
        comment: commentAbove(source, statement),
        production: 'unknown',
      };
      let defaultValue: Value;
      for (const property of config.properties) {
        if (
          !ts.isPropertyAssignment(property) ||
          !ts.isIdentifier(property.name)
        ) {
          problems.push(`${name} (line ${line}) has a property it cannot read`);
          continue;
        }
        const field = property.name.text;
        const value = property.initializer;
        if (field === 'default') {
          flag.default = value.getText(file);
          defaultValue = productionValue(value);
        } else if (field === 'key' || field === 'env' || field === 'kind') {
          if (ts.isStringLiteralLike(value)) flag[field] = value.text;
          else problems.push(`${name}.${field} (line ${line}) is no literal`);
        } else {
          problems.push(`${name} (line ${line}) has unknown field ${field}`);
        }
      }
      if (flag.key !== undefined) {
        flag.readKey =
          productSuffix !== undefined && flag.kind === undefined
            ? `${flag.key}${productSuffix}`
            : flag.key;
      }
      flag.production =
        defaultValue === 'unknown'
          ? 'unknown'
          : (defaultValue ?? (onWithoutDefault && flag.kind === undefined));
      flags.push(flag);
    }
  }

  walk(file, (node) => {
    if (
      ts.isCallExpression(node) &&
      ts.isIdentifier(node.expression) &&
      node.expression.text === 'defineFlag' &&
      !read.has(node)
    ) {
      problems.push(
        `line ${lineOf(node)}: defineFlag is not a top-level constant`
      );
    }
    if (ts.isIdentifier(node)) {
      const definition = definedIn.get(node.text);
      if (
        definition &&
        (node.pos < definition.pos || node.end > definition.end)
      ) {
        readHere.add(node.text);
      }
    }
  });

  return { flags, problems, readHere: [...readHere] };
}

/**
 * Flags nothing reads: the registry's own code does not, and none of
 * `sources` names them. Such a definition gates nothing.
 */
export function unreadFlags(
  registry: Registry,
  sources: Iterable<string>
): string[] {
  const names = registry.flags.map((flag) => flag.name);
  const unread = new Set(
    names.filter((name) => !registry.readHere.includes(name))
  );
  if (unread.size === 0) return [];
  const named = new RegExp(`\\b(?:${[...unread].join('|')})\\b`, 'g');
  for (const source of sources) {
    for (const match of source.matchAll(named)) unread.delete(match[0]);
    if (unread.size === 0) break;
  }
  return names.filter((name) => unread.has(name));
}

const TEST_FILE = /\.test\.|\.e2e\.|\/tests?\/|\/browser-test\//;

/**
 * Text of the app sources under `srcDir` that import the registry. Tests are
 * left out: a flag only a test names has no reader.
 */
export function readerSources(srcDir: string): string[] {
  const sources: string[] = [];
  const entries = readdirSync(srcDir, { recursive: true, encoding: 'utf8' });
  for (const entry of entries) {
    if (!/\.tsx?$/.test(entry)) continue;
    if (entry === REGISTRY_IN_SRC || TEST_FILE.test(`/${entry}`)) continue;
    const source = readFileSync(join(srcDir, entry), 'utf8');
    if (source.includes('featureFlags')) sources.push(source);
  }
  return sources;
}

function duplicates(values: (string | undefined)[]): string[] {
  const seen = new Set<string>();
  const repeated = new Set<string>();
  for (const value of values) {
    if (value === undefined) continue;
    if (seen.has(value)) repeated.add(value);
    seen.add(value);
  }
  return [...repeated];
}

/**
 * Why the registry is not fully classified. Empty when it is. `heldKeys` are
 * keys PostHog held before the v2 rule; no product capability may read one.
 */
export function registryProblems(
  registry: Registry,
  heldKeys: Iterable<string> = KEYS_AT_V2_BASE
): string[] {
  const problems = [...registry.problems];
  const held = new Set(heldKeys);
  for (const flag of registry.flags) {
    const isSwitch = flag.kind !== undefined;
    if (
      isSwitch &&
      !(SWITCH_KINDS as readonly string[]).includes(flag.kind ?? '')
    ) {
      problems.push(`${flag.name} has unknown kind ${flag.kind}`);
    }
    if (isSwitch && flag.comment.length === 0) {
      problems.push(`${flag.name} is a switch with no comment above it`);
    }
    if (flag.production === 'unknown') {
      problems.push(`${flag.name} has a default this script cannot evaluate`);
    }
    if (!isSwitch && flag.production === false) {
      problems.push(`${flag.name} is a product capability that is off`);
    }
    if (!isSwitch && flag.key !== undefined && flag.default !== undefined) {
      problems.push(
        `${flag.name} is a remote product capability with a default, so PostHog cannot switch it off`
      );
    }
    if (!isSwitch && flag.readKey !== undefined && held.has(flag.readKey)) {
      problems.push(
        `${flag.name} reads ${flag.readKey}, a key PostHog held before the v2 rule: a partial rollout there keeps it off`
      );
    }
  }
  for (const key of duplicates(registry.flags.map((flag) => flag.key))) {
    problems.push(`PostHog key ${key} is defined twice`);
  }
  for (const key of duplicates(registry.flags.map((flag) => flag.readKey))) {
    problems.push(`PostHog key ${key} is read by two flags`);
  }
  for (const env of duplicates(registry.flags.map((flag) => flag.env))) {
    problems.push(`env name ${env} is defined twice`);
  }
  return problems;
}

function labelOf(flag: RegistryFlag, before: RegistryFlag | undefined): Label {
  if (flag.kind === 'blocked') return 'blocked';
  if (flag.kind !== undefined) return 'switch';
  return before?.production === true ? 'already on' : 'turned on';
}

/** The written key of a flag that reads another one: nothing reads it. */
function oldKeyOf(flag: RegistryFlag): string | undefined {
  return flag.readKey !== flag.key ? flag.key : undefined;
}

/** One row per flag in either registry, labelled by what changed. */
export function compareRegistries(base: Registry, head: Registry): LedgerRow[] {
  const baseByName = new Map(base.flags.map((flag) => [flag.name, flag]));
  const headNames = new Set(head.flags.map((flag) => flag.name));
  const readNow = new Set(head.flags.map((flag) => flag.readKey));
  const rows: LedgerRow[] = head.flags.map((flag) => {
    const before = baseByName.get(flag.name);
    return {
      name: flag.name,
      label: labelOf(flag, before),
      key: flag.key,
      readKey: flag.readKey,
      archivable: oldKeyOf(flag),
      kind: flag.kind,
      before: before?.production,
      now: flag.production,
      default: flag.default,
      defaultBefore: before?.default,
    };
  });
  for (const flag of base.flags) {
    if (headNames.has(flag.name)) continue;
    rows.push({
      name: flag.name,
      label: 'gate removed',
      key: flag.key,
      archivable:
        flag.key !== undefined && !readNow.has(flag.key) ? flag.key : undefined,
      before: flag.production,
    });
  }
  return rows;
}

/** Rows for one registry on its own: no base to compare with. */
export function describeRegistry(registry: Registry): LedgerRow[] {
  return registry.flags.map((flag) => ({
    name: flag.name,
    label:
      flag.kind === 'blocked'
        ? 'blocked'
        : flag.kind !== undefined
          ? 'switch'
          : 'already on',
    key: flag.key,
    readKey: flag.readKey,
    archivable: oldKeyOf(flag),
    kind: flag.kind,
    now: flag.production,
    default: flag.default,
  }));
}

/** A `default` that is an expression, such as `DEV_MODE_ENV`. */
function buildDefault(text: string | undefined): string | undefined {
  return text === 'true' || text === 'false' ? undefined : text;
}

/**
 * The build-dependent `default` of a flag that is off in production: the one
 * it has, or the one it had at the base ref and lost.
 */
export function defaultNote(row: LedgerRow): string | undefined {
  if (row.now !== false) return undefined;
  const now = buildDefault(row.default);
  if (now !== undefined) return `default ${now}`;
  const before = buildDefault(row.defaultBefore);
  return before === undefined ? undefined : `default was ${before}`;
}

export function totals(rows: LedgerRow[]): Record<Label, number> {
  const counts = Object.fromEntries(
    LABELS.map((label) => [label, 0])
  ) as Record<Label, number>;
  for (const row of rows) counts[row.label] += 1;
  return counts;
}

function onOff(value: boolean | 'unknown' | undefined): string {
  if (value === undefined) return '-';
  if (value === 'unknown') return '?';
  return value ? 'on' : 'off';
}

function printRows(rows: LedgerRow[], compared: boolean): void {
  for (const label of LABELS) {
    const group = rows.filter((row) => row.label === label);
    if (group.length === 0) continue;
    console.log(`\n${label} (${group.length})`);
    for (const row of group) {
      const change = compared
        ? `${onOff(row.before)} -> ${onOff(row.now)}`
        : onOff(row.now);
      const detail = [
        row.kind,
        row.readKey && `reads ${row.readKey}`,
        row.archivable && `archivable ${row.archivable}`,
        defaultNote(row),
      ]
        .filter(Boolean)
        .join(', ');
      console.log(
        `  ${row.name}  ${change}${detail.length > 0 ? `  (${detail})` : ''}`
      );
    }
  }
}

function argValue(args: string[], name: string): string | undefined {
  const index = args.indexOf(name);
  return index === -1 ? undefined : args[index + 1];
}

function sourceAtRef(ref: string): string {
  return execFileSync('git', ['show', `${ref}:${REGISTRY_PATH}`], {
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
  });
}

function main(args: string[]): number {
  const baseRef = argValue(args, '--base');
  // `--file` and `--base-file` read registries from other paths, for tests.
  const file = argValue(args, '--file');
  const headFile = file ?? REGISTRY_FILE;
  const baseFile = argValue(args, '--base-file');
  // Readers are looked for next to this checkout's registry. A registry from
  // another path has its readers elsewhere: name them with `--src`.
  const srcDir = argValue(args, '--src') ?? (file ? undefined : SRC_DIR);
  const head = readRegistry(readFileSync(headFile, 'utf8'));
  const baseSource = baseFile
    ? readFileSync(baseFile, 'utf8')
    : baseRef
      ? sourceAtRef(baseRef)
      : undefined;
  const base = baseSource === undefined ? undefined : readRegistry(baseSource);
  const rows =
    base === undefined ? describeRegistry(head) : compareRegistries(base, head);
  const heldKeys = [
    ...KEYS_AT_V2_BASE,
    ...(base?.flags.flatMap((flag) => (flag.key ? [flag.key] : [])) ?? []),
  ];
  const problems = registryProblems(head, heldKeys);
  if (srcDir !== undefined) {
    for (const name of unreadFlags(head, readerSources(srcDir))) {
      problems.push(`${name} has no reader: delete the flag`);
    }
  }
  const counts = totals(rows);

  if (args.includes('--json')) {
    console.log(
      JSON.stringify(
        { total: rows.length, totals: counts, rows, problems },
        null,
        2
      )
    );
  } else {
    printRows(rows, baseSource !== undefined);
    console.log(
      `\n${rows.length} flags: ${LABELS.map((label) => `${counts[label]} ${label}`).join(', ')}`
    );
    for (const problem of problems) console.error(`problem: ${problem}`);
  }
  return problems.length === 0 ? 0 : 1;
}

if (import.meta.main) {
  process.exit(main(process.argv.slice(2)));
}

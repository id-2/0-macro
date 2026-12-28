import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { z } from 'zod';
import type { capabilityIndex } from './capabilities';
import { describeOperation, type EffectGraph, preview } from './effects';
import { type hostData, hostRequirements } from './host-data';

const strings = z.array(z.string());
const operationSchema = z
  .strictObject({
    name: z.string().min(1),
    group: z.string(),
    hint: z.enum(['read', 'write', 'send', 'delete']),
    annotations: z.strictObject({
      title: z.string(),
      readOnlyHint: z.boolean(),
      destructiveHint: z.boolean(),
      idempotentHint: z.boolean(),
      openWorldHint: z.boolean(),
    }),
    groupDifferences: strings,
    routeKeys: strings,
    missingRoutes: strings,
    fingerprint: z.hash('sha256'),
    status: z.enum(['mapped', 'unmapped', 'stale']),
    effects: z
      .array(
        z.strictObject({
          kind: z.string().min(1),
          when: z.string().optional(),
          documentAccess: z.string().optional(),
        })
      )
      .min(1)
      .nullable(),
  })
  .refine((row) => (row.status === 'mapped') === (row.effects !== null));

const hostSchema = z.strictObject({
  name: z.string().min(1),
  documented: strings,
  broker: z.string().nullable(),
  testing: z.string().nullable(),
  differs: z.boolean(),
});

export const snapshot = z
  .strictObject({
    version: z.literal(1),
    scope: z.literal('full'),
    operationCount: z.number().int(),
    operations: z.array(operationSchema).min(1),
    hostCount: z.number().int(),
    host: z.array(hostSchema).min(1),
  })
  .refine(
    (data) =>
      data.operationCount === data.operations.length &&
      data.hostCount === data.host.length,
    'Incomplete effect report'
  );

function byName<T extends { name: string }>(rows: T[]) {
  const result = new Map<string, T>();
  for (const row of rows) {
    if (result.has(row.name)) throw new Error(`Duplicate entry ${row.name}`);
    result.set(row.name, row);
  }
  return result;
}

function changes<T extends { name: string }>(before: T[], after: T[]) {
  const left = byName(before);
  const right = byName(after);
  const names = new Set([...left.keys(), ...right.keys()]);
  return [...names].sort().flatMap((name) => {
    const from = left.get(name) ?? null;
    const to = right.get(name) ?? null;
    return isDeepStrictEqual(from, to)
      ? []
      : [{ name, before: from, after: to }];
  });
}

export function compareEffects(
  previous: unknown,
  current: z.infer<typeof snapshot>
) {
  const baseline = snapshot.parse(previous);
  return {
    operations: changes(baseline.operations, current.operations),
    host: changes(baseline.host, current.host),
  };
}

/** Counts descriptor evidence, not permissions or executed effects. */
export function summarizeEffects(
  operations: Pick<z.infer<typeof operationSchema>, 'status'>[],
  host: Pick<
    z.infer<typeof hostSchema>,
    'documented' | 'broker' | 'testing' | 'differs'
  >[]
) {
  const sdk = { total: operations.length, mapped: 0, unmapped: 0, stale: 0 };
  for (const operation of operations) sdk[operation.status]++;

  const declarations = {
    total: host.length,
    matching: 0,
    different: 0,
    missing: 0,
  };
  for (const call of host) {
    if (
      !call.documented.length ||
      call.broker === null ||
      call.testing === null
    ) {
      declarations.missing++;
    } else if (call.differs) {
      declarations.different++;
    } else {
      declarations.matching++;
    }
  }
  return { version: 1, scope: 'summary', sdk, host: declarations } as const;
}

type ReportIndex = EffectGraph &
  Pick<ReturnType<typeof capabilityIndex>, 'operations'> & {
    documentedHost?: ReturnType<typeof hostData>;
  };

export function effectReport(
  sdkRoot: string,
  index: ReportIndex,
  args: string[]
) {
  const [name, value] = args;
  if (
    args.length > 2 ||
    (name === '--diff' && !value) ||
    (name === '--summary' && args.length !== 1)
  )
    throw new Error(
      'Expected [operation [options-json]], --summary or --diff <snapshot.json>'
    );

  if (name !== undefined && name !== '--diff' && name !== '--summary') {
    const entry = index.operations.find((op) => op.name === name);
    if (!entry) throw new Error(`Unknown SDK operation ${name}`);
    const operation = describeOperation(index, entry);
    if (value === undefined) return { operation };
    let options: unknown;
    try {
      options = JSON.parse(value);
    } catch (cause) {
      const detail = cause instanceof Error ? cause.message : String(cause);
      throw new Error(`Invalid options JSON for ${name}: ${detail}`, { cause });
    }
    return { operation, selected: preview(operation, options) };
  }

  const host = reportHost(sdkRoot, index);
  const operations = index.operations.map((op) => describeOperation(index, op));
  const report = {
    version: 1,
    scope: 'full',
    operationCount: operations.length,
    operations,
    hostCount: host.length,
    host,
  } as const;
  if (name === '--summary') return summarizeEffects(operations, host);
  if (value === undefined) return report;
  let previous: unknown;
  try {
    previous = JSON.parse(readFileSync(value, 'utf8'));
  } catch (cause) {
    const detail = cause instanceof Error ? cause.message : String(cause);
    throw new Error(`Invalid --diff snapshot ${value}: ${detail}`, { cause });
  }
  return compareEffects(previous, report);
}

export function reportHost(sdkRoot: string, index: ReportIndex) {
  if (!index.documentedHost)
    throw new Error('Expected the full capability index');
  return hostRequirements(
    index.documentedHost,
    readFileSync(
      join(
        sdkRoot,
        '../../apps/web/src/lib/extension-host/primitives/broker.ts'
      ),
      'utf8'
    ),
    readFileSync(join(sdkRoot, '../extension-sdk/src/testing.ts'), 'utf8')
  );
}

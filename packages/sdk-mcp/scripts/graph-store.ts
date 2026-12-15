import { createHash, randomUUID } from 'node:crypto';
import {
  existsSync,
  linkSync,
  mkdirSync,
  readFileSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { z } from 'zod';

const digest = z.hash('sha256').regex(/^[0-9a-f]{64}$/);
const strings = z.array(z.string());
const name = z
  .string()
  .min(1)
  .refine((s) => !Object.hasOwn(Object.prototype, s));
const definition = z.strictObject({
  source: z.string(),
  calls: strings,
  routes: strings,
  boundaries: strings,
  form: z.enum(['method', 'function', 'expression', 'test']).optional(),
});
const graph = z.strictObject({
  version: z.literal(1),
  operations: z.record(name, name),
  definitions: z.record(name, digest),
});
const revision = z.strictObject({ graph, parents: z.array(digest).max(2) });
export type GraphDefinition = z.output<typeof definition>;
export type GraphSnapshot = z.output<typeof graph>;

export function hash(text: string) {
  return createHash('sha256').update(text).digest('hex');
}

// Keep the store private. Hard links publish fully written bytes without
// replacing an existing object when several processes index the same source.
export function publish(file: string, text: string) {
  if (!existsSync(file)) {
    const temp = file + '.' + randomUUID();
    writeFileSync(temp, text, { flag: 'wx', mode: 0o600 });
    try {
      linkSync(temp, file);
    } catch (error) {
      if (!existsSync(file)) throw error;
    } finally {
      unlinkSync(temp);
    }
  }
  if (readFileSync(file, 'utf8') !== text)
    throw new Error('Store content mismatch');
}

function ordered(values: Record<string, string>) {
  return Object.fromEntries(
    Object.keys(values)
      .sort()
      .map((key) => [key, values[key]])
  );
}

export class GraphStore {
  private readonly objects: string;
  constructor(readonly directory: string) {
    if (!directory) throw new Error('Expected a private store directory');
    this.objects = join(directory, 'objects');
    mkdirSync(this.objects, { recursive: true, mode: 0o700 });
  }

  private save(value: unknown) {
    const text = JSON.stringify(value);
    const id = hash(text);
    publish(join(this.objects, id), text);
    return id;
  }

  private read(id: string): unknown {
    const file = join(this.objects, digest.parse(id));
    const text = readFileSync(file, 'utf8');
    if (hash(text) !== id) throw new Error('Store content mismatch');
    return JSON.parse(text);
  }

  putDefinition(input: GraphDefinition) {
    return this.save(definition.parse(input));
  }

  readDefinition = (id: string) => definition.parse(this.read(id));

  readRevision(id: string) {
    return revision.parse(this.read(id));
  }

  commit(input: GraphSnapshot, parents: string[]) {
    const parsed = graph.parse(input);
    const entries = new Map(Object.entries(parsed.definitions));
    for (const key of Object.values(parsed.operations)) {
      if (!entries.has(key)) throw new Error('Missing operation target ' + key);
    }
    for (const id of new Set(entries.values())) {
      for (const key of this.readDefinition(id).calls) {
        if (!entries.has(key)) throw new Error('Missing dependency ' + key);
      }
    }
    const stable = {
      version: 1,
      operations: ordered(parsed.operations),
      definitions: ordered(parsed.definitions),
    };
    for (const parent of parents) {
      const previous = this.readRevision(parent);
      if (
        parents.length === 1 &&
        JSON.stringify(previous.graph) === JSON.stringify(stable)
      )
        return parent;
    }
    return this.save(revision.parse({ graph: stable, parents }));
  }

  /** Traverse a named root without ever interpreting stored text as code. */
  slice(graph: GraphSnapshot, operation: string) {
    const key = graph.operations[operation];
    if (!Object.hasOwn(graph.operations, operation) || !key)
      throw new Error('Unknown SDK operation ' + operation);
    const labels = new Set([key]);
    const entries = new Map<string, GraphDefinition>();
    for (const label of labels) {
      const id = graph.definitions[label];
      if (!id || !Object.hasOwn(graph.definitions, label))
        throw new Error('Missing dependency ' + label);
      const node = this.readDefinition(id);
      entries.set(label, node);
      for (const call of node.calls) labels.add(call);
    }
    const tests = [];
    for (const [path, id] of Object.entries(graph.definitions)) {
      if (!path.endsWith('.test.ts')) continue;
      const file = this.readDefinition(id);
      if (file.form === 'test' && file.calls.some((name) => labels.has(name)))
        tests.push({ path, source: file.source });
    }
    return {
      operation,
      root: key,
      definitions: Object.fromEntries(entries),
      tests,
    };
  }

  history(start: string, operation: string) {
    const revisions = [];
    const queue = new Set([start]);
    for (const id of queue) {
      // Walk all parents, including both sides of a successful merge.
      const { graph, parents } = this.readRevision(id);
      for (const parent of parents) queue.add(parent);
      const root = graph.operations[operation];
      const key =
        Object.hasOwn(graph.operations, operation) && root
          ? graph.definitions[root]
          : undefined;
      revisions.push({ id, parents, definition: key ?? null });
    }
    return revisions;
  }
}

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { z } from 'zod';
import { services } from '../../sdk/services';
import { AdapterInput } from './openapi-input';

type Source = { service: string; document: unknown };
const methods = z.enum(['get', 'post', 'put', 'patch', 'delete', 'head']);
const item = z.record(z.string(), z.unknown());
const documentSchema = z.object({
  openapi: z.string().regex(/^3\.[01]\.\d+$/),
  paths: z.record(z.string(), item),
  components: item.optional(),
});
type Route = { service: string; path: string; method: string };
export type Adapter = Route & {
  name: string;
  operationId: string;
  reservedPathValues: Record<string, string>[];
  inputSchema: ReturnType<AdapterInput['build']>;
};

function credentials(components: Record<string, unknown>) {
  const reserved = new Set<string>();
  for (const entry of Object.values(
    item.parse(components.securitySchemes ?? {})
  )) {
    const scheme = item.parse(entry);
    if ('$ref' in scheme) throw new Error('unsupported-security-reference');
    if (scheme.type === 'apiKey') reserved.add(z.string().parse(scheme.name));
  }
  return reserved;
}

type Sibling = {
  path: string;
  parts: (string | null)[];
  methods: string[];
};

function segments(path: string) {
  try {
    return path
      .split('/')
      .map((part) =>
        /^\{[^{}]+\}$/.test(part) ? null : decodeURIComponent(part)
      );
  } catch {
    // A malformed escape cannot match a path the planner can encode.
    return [];
  }
}

// A router can select a literal path before it looks at the HTTP method.
// Pin the conflicting combinations, even for routes we cannot generate.
function reservedPathValues(route: Route, siblings: Sibling[]) {
  const reserved: Record<string, string>[] = [];
  if (!route.path.includes('{')) return reserved;
  const parts = route.path.split('/');
  for (const sibling of siblings) {
    if (sibling.path === route.path || sibling.parts.length !== parts.length)
      continue;
    const values: Record<string, string> = {};
    let mixed = false;
    let broader = false;
    const overlaps = sibling.parts.every((literal, i) => {
      const own = parts[i];
      if (own === undefined) return false;
      if (literal === null) {
        if (!own.startsWith('{')) broader = true;
        return true;
      }
      if (/[{}]/.test(literal)) {
        mixed = true;
        return true;
      }
      if (!own.startsWith('{')) return own === literal;
      values[own.slice(1, -1)] = literal;
      return true;
    });
    if (!overlaps) continue;
    if (mixed) throw new Error('ambiguous-template');
    if (Object.keys(values).length) reserved.push(values);
    else if (!broader && sibling.methods.includes(route.method))
      throw new Error('ambiguous-template');
  }
  return reserved;
}

function compile(
  route: Route,
  params: unknown,
  entry: unknown,
  input: AdapterInput,
  siblings: Sibling[]
) {
  const op = item.parse(entry);
  if (op.deprecated || op.callbacks || '$ref' in op)
    throw new Error('unsupported-operation');
  const operationId = z
    .string()
    .regex(/^[\w.-]+$/)
    .parse(op.operationId);
  const inputSchema = input.build(route.path, params, op, route.method);
  // Duplicate operation ids and truncation never select a sibling route.
  const digest = createHash('sha256')
    .update(JSON.stringify(route))
    .digest('hex');
  const prefix = (route.service + '.' + operationId).slice(0, 47);
  return {
    ...route,
    operationId,
    name: prefix + '-' + digest.slice(0, 16),
    reservedPathValues: reservedPathValues(route, siblings),
    inputSchema,
  };
}

/** Offline only. The caller owns the service names, hosts, credentials and permissions. */
export function generateAdapters(sources: Iterable<Source>) {
  const adapters: Adapter[] = [];
  const rejected: (Route & { reason: string })[] = [];
  const seen = new Set<string>();
  const ids = new Set<string>();
  for (const { service, document } of sources) {
    if (!/^[\w.-]+$/.test(service) || seen.has(service))
      throw new Error('Invalid or duplicate service');
    seen.add(service);
    const { paths, components = {} } = documentSchema.parse(document);
    const reserved = credentials(components);
    const siblings = Object.keys(paths)
      .sort()
      .map((path) => ({
        path,
        parts: segments(path),
        methods: Object.keys(paths[path] ?? {}).map((method) =>
          method.toUpperCase()
        ),
      }));
    for (const [path, pathItem] of Object.entries(paths)) {
      for (const [method, entry] of Object.entries(pathItem)) {
        if (
          ['description', 'summary', 'parameters', 'servers'].includes(
            method
          ) ||
          method.startsWith('x-')
        )
          continue;
        const route = { service, method: method.toUpperCase(), path };
        try {
          if ('$ref' in pathItem || !methods.safeParse(method).success)
            throw new Error('unsupported-route');
          const next = compile(
            route,
            pathItem.parameters,
            entry,
            new AdapterInput(components, reserved),
            siblings
          );
          if (ids.has(next.name)) throw new Error('duplicate-name');
          ids.add(next.name);
          adapters.push(next);
        } catch (error) {
          const reason =
            error instanceof Error && !(error instanceof z.ZodError)
              ? error.message
              : 'unsupported-input';
          rejected.push({ ...route, reason });
        }
      }
    }
  }
  const summary = {
    services: seen.size,
    operations: adapters.length + rejected.length,
    generated: adapters.length,
    rejected: rejected.length,
  };
  return { version: 1, summary, adapters, rejected };
}

const scalar = z.union([z.string(), z.number(), z.boolean()]);
const envelope = z.strictObject({
  path: z.record(z.string(), scalar).optional(),
  query: z
    .record(z.string(), z.union([scalar, z.array(scalar).min(1)]))
    .optional(),
  body: z.unknown().optional(),
});

// Compile the closed shapes emitted by AdapterInput. JSON Schema counts
// code points, whereas the built-in string length checks count UTF-16 units.
function validator(schema: z.core.JSONSchema.JSONSchema | boolean): z.ZodType {
  if (typeof schema === 'boolean') throw new Error('Unexpected schema');
  if (schema.anyOf) return z.union(schema.anyOf.map(validator));
  if (schema.type === 'object') {
    const shape = Object.entries(schema.properties ?? {}).map(
      ([name, field]) => {
        const item = validator(field);
        return [name, schema.required?.includes(name) ? item : item.optional()];
      }
    );
    return z.strictObject(Object.fromEntries(shape));
  }
  if (schema.type === 'array' && schema.items && !Array.isArray(schema.items)) {
    let array = z.array(validator(schema.items));
    if (schema.minItems !== undefined) array = array.min(schema.minItems);
    if (schema.maxItems !== undefined) array = array.max(schema.maxItems);
    return array;
  }
  const { minLength, maxLength, ...base } = schema;
  const field = z.fromJSONSchema(base);
  if (minLength === undefined && maxLength === undefined) return field;
  return field.refine((value) => {
    if (typeof value !== 'string') return true;
    const count = Array.from(value).length;
    return count >= (minLength ?? 0) && count <= (maxLength ?? Infinity);
  });
}

/** Pass an adapter selected from the trusted catalog. Only arguments come from the model. */
export function planRequest(adapter: Adapter, input: unknown) {
  const parsed = validator(adapter.inputSchema).safeParse(input);
  if (!parsed.success) throw new Error('Invalid adapter input');
  const args = envelope.parse(parsed.data);
  for (const values of adapter.reservedPathValues) {
    if (Object.entries(values).every(([k, v]) => String(args.path?.[k]) === v))
      throw new Error('Path selects another route');
  }
  const path = adapter.path.replace(/\{([\w.-]+)\}/g, (_, key: string) => {
    const value = String(args.path?.[key] ?? '');
    if (!value || value === '.' || value === '..' || /[\\/%]/.test(value))
      throw new Error('Unsafe path argument');
    return encodeURIComponent(value);
  });
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(args.query ?? {})) {
    for (const field of Array.isArray(value) ? value : [value])
      query.append(name, String(field));
  }
  return {
    service: adapter.service,
    method: adapter.method,
    path: query.size ? path + '?' + query.toString() : path,
    ...(args.body === undefined ? {} : { body: JSON.stringify(args.body) }),
  };
}

export function* files(args: string[]) {
  const defaults = services.map(
    (name) =>
      name + '=' + join(import.meta.dirname, '../../sdk/specs', name + '.json')
  );
  for (const arg of args.length ? args : defaults) {
    const split = arg.indexOf('=');
    if (split < 1 || split === arg.length - 1)
      throw new Error('Expected service=local-file.json');
    const document: unknown = JSON.parse(
      readFileSync(arg.slice(split + 1), 'utf8')
    );
    yield { service: arg.slice(0, split), document };
  }
}

function* synthetic() {
  for (let i = 0; i < 1000; i++) {
    const paths = Object.fromEntries(
      Array.from({ length: 50 }, (_, j) => [
        '/items/' + j + '/{id}',
        {
          get: {
            operationId: 'read' + j,
            parameters: [
              {
                name: 'id',
                in: 'path',
                required: true,
                schema: { type: 'string' },
              },
              {
                name: 'limit',
                in: 'query',
                schema: { type: 'integer', minimum: 1 },
              },
            ],
          },
        },
      ])
    );
    yield { service: 'sample' + i, document: { openapi: '3.1.0', paths } };
  }
}

if (import.meta.main) {
  const args = process.argv.slice(2);
  const bench = args.length === 1 && args[0] === '--benchmark';
  const summary = args[0] === '--summary';
  const start = performance.now();
  const output = generateAdapters(
    bench ? synthetic() : files(summary ? args.slice(1) : args)
  );
  const result = bench
    ? { ...output.summary, elapsedMs: Math.round(performance.now() - start) }
    : summary
      ? output.summary
      : output;
  await Bun.write(Bun.stdout, JSON.stringify(result) + '\n');
}

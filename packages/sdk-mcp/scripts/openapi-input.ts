import { z } from 'zod';

const record = z.record(z.string(), z.unknown());
const names = z.array(z.string());
const limit = z.int().nonnegative().optional();
const scalar = z.enum(['string', 'boolean', 'number', 'integer']);
const schemaShape = z.strictObject({
  type: z.union([scalar, z.enum(['object', 'array']), names]),
  format: z.string().optional(),
  properties: record.optional(),
  required: names.optional(),
  items: z.unknown().optional(),
  enum: names.min(1).optional(),
  additionalProperties: z.literal(false).optional(),
  minimum: z.number().optional(),
  maximum: z.number().optional(),
  minLength: limit,
  maxLength: limit,
  minItems: limit,
  maxItems: limit,
  nullable: z.boolean().optional(),
});
const parameterShape = z.strictObject({
  in: z.enum(['path', 'query']),
  name: z.string(),
  required: z.boolean().optional(),
  style: z.string().optional(),
  explode: z.boolean().optional(),
  allowReserved: z.literal(false).optional(),
  schema: z.unknown(),
});
const bodyShape = z.strictObject({
  required: z.boolean().optional(),
  content: z.strictObject({
    'application/json': z.strictObject({ schema: z.unknown() }),
  }),
});
const annotations = new Set([
  'title',
  'description',
  'default',
  'example',
  'examples',
  'deprecated',
]);

// Never forward free text, example values or defaults from a specification.
function definition(value: unknown) {
  return Object.fromEntries(
    Object.entries(record.parse(value)).filter(([key]) => !annotations.has(key))
  );
}

function local(
  value: unknown,
  components: Record<string, unknown>,
  group: string
) {
  const item = definition(value);
  if (!('$ref' in item)) return item;
  const ref = z.strictObject({ $ref: z.string() }).parse(item).$ref;
  const prefix = '#/components/' + group + '/';
  const key = ref.slice(prefix.length);
  if (!ref.startsWith(prefix) || !/^[-.\w]+$/.test(key))
    throw new Error('unsupported-reference');
  const table = components[group];
  if (
    !table ||
    typeof table !== 'object' ||
    Array.isArray(table) ||
    !Object.hasOwn(table, key)
  )
    throw new Error('missing-reference');
  return definition(Reflect.get(table, key));
}

type Schema = z.core.JSONSchema.JSONSchema;
type Field = { name: string; required: boolean; schema: Schema };
function object(fields: Field[]) {
  return {
    type: 'object' as const,
    properties: Object.fromEntries(
      fields.map(({ name, schema }) => [name, schema])
    ),
    required: fields.filter((f) => f.required).map((f) => f.name),
    additionalProperties: false,
  };
}

/** Small, closed OpenAPI input subset. No URLs, authentication, or response conversion. */
export class AdapterInput {
  private remaining = 512;
  constructor(
    private readonly components: Record<string, unknown>,
    private readonly credentials: ReadonlySet<string>
  ) {}

  private checkName(name: string) {
    if (
      !/^[a-zA-Z_][\w.-]*$/.test(name) ||
      name in Object.prototype ||
      name === 'prototype'
    )
      throw new Error('unsafe-field');
    if (
      this.credentials.has(name) ||
      /authorization|cookie|password|secret|token|api[_-]?key|credential/i.test(
        name
      )
    )
      throw new Error('credential-field');
  }

  private fields(
    properties: Record<string, unknown>,
    required: string[],
    depth: number
  ) {
    if (required.some((name) => !Object.hasOwn(properties, name)))
      throw new Error('unknown-required-field');
    return Object.entries(properties).map(([name, item]) => {
      this.checkName(name);
      return {
        name,
        required: required.includes(name),
        schema: this.schema(item, depth + 1),
      };
    });
  }

  private schema(raw: unknown, depth: number, url = false): Schema {
    if (--this.remaining < 0 || depth > 16) throw new Error('schema-budget');
    const resultSchema = schemaShape.safeParse(
      local(raw, this.components, 'schemas')
    );
    if (!resultSchema.success) throw new Error('unsupported-schema');
    const data = resultSchema.data;
    const {
      type,
      nullable,
      properties,
      required,
      items,
      additionalProperties,
      ...checks
    } = data;
    const kind = scalarOrContainer(type);
    let result: Schema;
    if (kind === 'object') {
      const fields = this.fields(properties ?? {}, required ?? [], depth);
      // An unconstrained payload can carry arbitrary arguments. Advertising
      // only {} would silently discard the contract, even inside an array.
      if (!fields.length && additionalProperties !== false)
        throw new Error('unbounded-object');
      result = object(fields);
    } else if (kind === 'array') {
      result = { type: 'array', items: this.schema(items, depth + 1, url) };
    } else {
      result = { type: kind };
    }
    if (
      data.enum &&
      (kind !== 'string' ||
        nullable ||
        Array.isArray(type) ||
        Object.keys(checks).length !== 1)
    )
      throw new Error('unsupported-enum');
    if (data.format !== undefined) applyFormat(kind, checks);
    Object.assign(result, checks);
    // URL parameters have no wire representation for null. Optional fields
    // can be omitted, while an explicit null must be rejected by the planner.
    if (!url && (nullable || Array.isArray(type)))
      return { anyOf: [result, { type: 'null' }] };
    return result;
  }

  private parameters(raw: unknown) {
    const result = new Map<string, Field & { location: 'path' | 'query' }>();
    if (raw === undefined) return result;
    for (const item of z.array(z.unknown()).parse(raw)) {
      const parsed = parameterShape.safeParse(
        local(item, this.components, 'parameters')
      );
      if (!parsed.success) throw new Error('unsupported-parameter');
      const param = parsed.data;
      this.checkName(param.name);
      const path = param.in === 'path';
      if (path && !param.required) throw new Error('optional-path');
      if (
        param.style !== undefined &&
        param.style !== (path ? 'simple' : 'form')
      )
        throw new Error('unsupported-style');
      const schema = this.schema(param.schema, 0, true);
      if (
        !scalar.safeParse(schema.type).success &&
        (path || !queryList(schema, param.explode))
      )
        throw new Error('unsupported-serialization');
      // An empty repeated query value is indistinguishable from omission.
      if (schema.type === 'array')
        schema.minItems = Math.max(1, schema.minItems ?? 0);
      const id = param.in + ':' + param.name;
      if (result.has(id)) throw new Error('duplicate-parameter');
      result.set(id, {
        name: param.name,
        location: param.in,
        schema,
        required: !!param.required,
      });
    }
    return result;
  }

  build(
    path: string,
    shared: unknown,
    op: Record<string, unknown>,
    method: string
  ) {
    const params = new Map([
      ...this.parameters(shared),
      ...this.parameters(op.parameters),
    ]);
    const fields: Field[] = [];
    for (const location of ['path', 'query']) {
      const entries = [...params.values()].filter(
        (field) => field.location === location
      );
      if (location === 'path')
        checkPath(
          path,
          entries.map((f) => f.name)
        );
      if (entries.length)
        fields.push({
          name: location,
          required: entries.some((field) => field.required),
          schema: object(entries),
        });
    }
    if (op.requestBody !== undefined) {
      if (method === 'GET' || method === 'HEAD')
        throw new Error('unexpected-body');
      const parsed = bodyShape.safeParse(
        local(op.requestBody, this.components, 'requestBodies')
      );
      if (!parsed.success) throw new Error('unsupported-media');
      const body = parsed.data;
      fields.push({
        name: 'body',
        required: !!body.required,
        schema: this.schema(body.content['application/json'].schema, 0),
      });
    }
    return object(fields);
  }
}

function scalarOrContainer(type: z.infer<typeof schemaShape>['type']) {
  let kind = type;
  if (Array.isArray(kind)) {
    const [only, extra] = kind.filter((k) => k !== 'null');
    if (!only || extra !== undefined || !kind.includes('null'))
      throw new Error('unsupported-union');
    kind = z
      .enum(['object', 'array', 'boolean', 'integer', 'string', 'number'])
      .parse(only);
  }
  return kind;
}

function queryList(schema: Schema, explode: boolean | undefined) {
  const { items } = schema;
  return (
    schema.type === 'array' &&
    explode !== false &&
    items &&
    typeof items === 'object' &&
    !Array.isArray(items) &&
    scalar.safeParse(items.type).success
  );
}

function checkPath(path: string, names: string[]) {
  const variables = new Set<string>();
  if (!path.startsWith('/')) throw new Error('unsafe-path');
  for (const part of path.slice(1).split('/')) {
    const variable = /^\{([\w.-]+)\}$/.exec(part)?.[1];
    if (variable) variables.add(variable);
    else if (!/^[\w.~:-]+$/.test(part) || part === '.' || part === '..')
      throw new Error('unsafe-path');
  }
  if (
    names.length !== variables.size ||
    names.some((name) => !variables.has(name))
  )
    throw new Error('path-mismatch');
}

function applyFormat(kind: string, checks: Schema) {
  if (
    kind === 'string' &&
    ['date', 'date-time', 'uuid', 'email'].includes(checks.format ?? '')
  )
    return;
  if (kind === 'integer' && checks.format === 'int32') {
    checks.minimum = Math.max(-2147483648, checks.minimum ?? -2147483648);
    checks.maximum = Math.min(2147483647, checks.maximum ?? 2147483647);
    return;
  }
  if (kind === 'integer' && checks.format === 'int64') return;
  if (kind === 'number' && ['double', 'float'].includes(checks.format ?? ''))
    return;
  throw new Error('unsupported-format');
}

import { z } from 'zod';
import { InputSchema, local, type OpenApiDialect } from './openapi-schema';

const scalar = z.enum(['string', 'boolean', 'number', 'integer']);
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
  private readonly schemas: InputSchema;

  constructor(
    private readonly components: Record<string, unknown>,
    credentials: ReadonlySet<string>,
    dialect: OpenApiDialect = '3.1'
  ) {
    this.schemas = new InputSchema(components, credentials, dialect);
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
      this.schemas.checkName(param.name);
      const path = param.in === 'path';
      if (path && !param.required) throw new Error('optional-path');
      if (
        param.style !== undefined &&
        param.style !== (path ? 'simple' : 'form')
      )
        throw new Error('unsupported-style');
      const schema = this.schemas.build(param.schema, true);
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
        schema: this.schemas.build(body.content['application/json'].schema),
      });
    }
    return object(fields);
  }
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

import { z } from 'zod';

type Schema = z.core.JSONSchema.JSONSchema;
export type OpenApiDialect = '3.0' | '3.1';

const record = z.record(z.string(), z.unknown());
const names = z.array(z.string());
const kind = z.enum([
  'string',
  'boolean',
  'number',
  'integer',
  'object',
  'array',
  'null',
]);
const primitive = z.union([z.string(), z.number(), z.boolean(), z.null()]);
const limit = z.int().nonnegative().optional();
const branches = z.array(z.unknown()).min(1).optional();
const schemaShape = z.strictObject({
  $ref: z.string().optional(),
  type: z.union([kind, z.array(kind).min(1)]).optional(),
  format: z.string().optional(),
  properties: record.optional(),
  required: names.optional(),
  items: z.unknown().optional(),
  enum: z.array(primitive).min(1).optional(),
  const: primitive.optional(),
  additionalProperties: z.literal(false).optional(),
  minimum: z.number().optional(),
  maximum: z.number().optional(),
  minLength: limit,
  maxLength: limit,
  minItems: limit,
  maxItems: limit,
  nullable: z.boolean().optional(),
  allOf: branches,
  anyOf: branches,
  oneOf: branches,
});
type Input = z.infer<typeof schemaShape>;

const annotations = new Set([
  'title',
  'description',
  'default',
  'example',
  'examples',
  'deprecated',
]);

// Descriptions and example values never enter a generated adapter descriptor.
export function definition(value: unknown) {
  return Object.fromEntries(
    Object.entries(record.parse(value)).filter(([key]) => !annotations.has(key))
  );
}

function parseSchema(raw: unknown, dialect: OpenApiDialect) {
  const parsed = schemaShape.safeParse(definition(raw));
  if (!parsed.success) throw new Error('unsupported-schema');
  const data = parsed.data;
  if (data.enum && new Set(data.enum).size !== data.enum.length)
    throw new Error('unsupported-enum');
  if (data.required && new Set(data.required).size !== data.required.length)
    throw new Error('unsupported-schema');
  if (
    (dialect === '3.1' && data.nullable !== undefined) ||
    (dialect === '3.0' &&
      (Array.isArray(data.type) || data.type === 'null' || 'const' in data))
  )
    throw new Error('unsupported-schema');
  return data;
}

function reference(
  ref: string,
  components: Record<string, unknown>,
  group: string
) {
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
  return Reflect.get(table, key);
}

/** Reference Objects for parameters and request bodies have no schema siblings. */
export function local(
  value: unknown,
  components: Record<string, unknown>,
  group: string
) {
  let item = definition(value);
  for (let depth = 0; '$ref' in item; depth++) {
    if (depth === 16) throw new Error('schema-budget');
    const ref = z.strictObject({ $ref: z.string() }).parse(item).$ref;
    item = definition(reference(ref, components, group));
  }
  return item;
}

function intersection(parts: Schema[]): Schema {
  const [only] = parts;
  if (!only) throw new Error('unsupported-schema');
  return parts.length === 1 ? only : { allOf: parts };
}

function union(parts: Schema[]): Schema {
  const [only] = parts;
  if (!only) throw new Error('unsupported-schema');
  return parts.length === 1 ? only : { anyOf: parts };
}

const jsonKinds = ['string', 'number', 'boolean', 'null', 'object', 'array'];

function valueKind(value: unknown) {
  if (value === null) return 'null';
  if (Array.isArray(value)) return 'array';
  return typeof value;
}

// This is an overapproximation: numeric ranges and discriminator values do
// not prove disjointness here. Integer and number overlap in JSON.
function possibleKinds(schema: Schema | boolean): Set<string> {
  if (typeof schema === 'boolean') return new Set(schema ? jsonKinds : []);
  if (schema.allOf) {
    let kinds = new Set(jsonKinds);
    for (const branch of schema.allOf) {
      const allowed = possibleKinds(branch);
      kinds = new Set([...kinds].filter((kind) => allowed.has(kind)));
    }
    return kinds;
  }
  const branches = schema.anyOf ?? schema.oneOf;
  if (branches)
    return new Set(branches.flatMap((branch) => [...possibleKinds(branch)]));
  if (schema.type) {
    const types = Array.isArray(schema.type) ? schema.type : [schema.type];
    return new Set(types.map((type) => (type === 'integer' ? 'number' : type)));
  }
  if ('const' in schema) return new Set([valueKind(schema.const)]);
  if (schema.enum) return new Set(schema.enum.map(valueKind));
  return new Set(jsonKinds);
}

function hasFormat(value: unknown): boolean {
  return (
    !!value &&
    typeof value === 'object' &&
    Object.entries(value).some(
      ([name, child]) =>
        (name === 'format' && typeof child === 'string') || hasFormat(child)
    )
  );
}

function literalValues(schema: Schema | boolean): Set<unknown> | undefined {
  if (typeof schema === 'boolean') return;
  if ('const' in schema) return new Set([schema.const]);
  if (schema.enum) return new Set(schema.enum);
  let values: Set<unknown> | undefined;
  for (const branch of schema.allOf ?? []) {
    const next = literalValues(branch);
    if (next)
      values = values
        ? new Set([...values].filter((value) => next.has(value)))
        : next;
  }
  return values;
}

// Only required literal fields prove that two object branches cannot match
// together. Optional tags and alternatives do not supply such a proof.
function requiredLiterals(schema: Schema | boolean): Map<string, Set<unknown>> {
  const result = new Map<string, Set<unknown>>();
  if (typeof schema === 'boolean') return result;
  if (schema.type === 'object') {
    for (const name of schema.required ?? []) {
      const property = schema.properties?.[name];
      const values =
        property === undefined ? undefined : literalValues(property);
      if (values) result.set(name, values);
    }
  }
  for (const branch of schema.allOf ?? []) {
    for (const [name, values] of requiredLiterals(branch)) {
      const previous = result.get(name);
      result.set(
        name,
        previous
          ? new Set([...previous].filter((value) => values.has(value)))
          : values
      );
    }
  }
  return result;
}

function disjointLiterals(
  left: Map<string, Set<unknown>>,
  right: Map<string, Set<unknown>>
) {
  return [...left].some(([name, values]) => {
    const other = right.get(name);
    return other && ![...values].some((value) => other.has(value));
  });
}

function checkFormattedUnion(branches: Schema[]) {
  const facts = branches.map((schema) => ({
    formatted: hasFormat(schema),
    kinds: possibleKinds(schema),
    literals: requiredLiterals(schema),
  }));
  if (
    facts.some(
      ({ formatted, kinds, literals }, i) =>
        formatted &&
        facts.some(
          (peer, j) =>
            i !== j &&
            [...kinds].some((kind) => peer.kinds.has(kind)) &&
            !disjointLiterals(literals, peer.literals)
        )
    )
  )
    throw new Error('unsupported-formatted-union');
}

/** A finite input subset; unsupported contracts remain absent from the catalog. */
export class InputSchema {
  private remaining = 512;
  private expansions = 2048;

  constructor(
    private readonly components: Record<string, unknown>,
    private readonly credentials: ReadonlySet<string>,
    private readonly dialect: OpenApiDialect
  ) {}

  checkName(name: string) {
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

  build(raw: unknown, url = false) {
    const schema = this.close(this.source(raw, 0, url));
    // Composition guards retain original branches as well as closed inputs.
    // Bound their total size, not only the number of source nodes traversed.
    let nodes = 4096;
    const visit = (value: unknown) => {
      if (--nodes < 0) throw new Error('schema-budget');
      if (value && typeof value === 'object')
        for (const child of Object.values(value)) visit(child);
    };
    visit(schema);
    return schema;
  }

  private source(raw: unknown, depth: number, url: boolean): Schema {
    if (--this.remaining < 0 || depth > 16) throw new Error('schema-budget');
    const data = parseSchema(raw, this.dialect);

    if (data.$ref !== undefined) {
      const { $ref, ...siblings } = data;
      const target = this.source(
        reference($ref, this.components, 'schemas'),
        depth + 1,
        url
      );
      if (!Object.keys(siblings).length) return target;
      if (this.dialect === '3.0') throw new Error('unsupported-reference');
      // A constraint-only sibling applies to the same already-typed value.
      // Inheriting that type preserves the conjunction without an untyped
      // validator that might accidentally constrain a different JSON kind.
      const hasBaseSibling = Object.keys(siblings).some(
        (key) => key !== 'allOf' && key !== 'anyOf' && key !== 'oneOf'
      );
      if (!siblings.type && hasBaseSibling && typeof target.type === 'string')
        siblings.type = kind.parse(target.type);
      return intersection([target, this.source(siblings, depth + 1, url)]);
    }

    const { allOf, anyOf, oneOf, ...base } = data;
    const parts: Schema[] = [];
    if (Object.keys(base).length) parts.push(this.base(base, depth, url));
    if (allOf)
      parts.push(...allOf.map((branch) => this.source(branch, depth + 1, url)));
    if (anyOf)
      parts.push({
        anyOf: anyOf.map((branch) => this.source(branch, depth + 1, url)),
      });
    if (oneOf) {
      const branches = oneOf.map((branch) =>
        this.source(branch, depth + 1, url)
      );
      // Format validators can be stricter than the source dialect. Narrowing
      // a branch could turn two original matches into one. Only advertise
      // formatted branches whose JSON kinds or required tags are disjoint.
      checkFormattedUnion(branches);
      parts.push({ oneOf: branches });
    }
    // A schema with only annotations (or no keywords) accepts any JSON value.
    if (!parts.length) return {};
    return intersection(parts);
  }

  private base(
    data: Omit<Input, 'allOf' | 'anyOf' | 'oneOf' | '$ref'>,
    depth: number,
    url: boolean
  ): Schema {
    const {
      type,
      nullable,
      properties,
      required,
      items,
      additionalProperties,
      ...checks
    } = data;
    if (type === undefined) {
      if (
        [nullable, properties, required, items, additionalProperties].some(
          (value) => value !== undefined
        ) ||
        Object.keys(checks).some((key) => key !== 'enum' && key !== 'const')
      )
        throw new Error('unsupported-schema');
      return checks;
    }
    const types = Array.isArray(type) ? type : [type];
    if (new Set(types).size !== types.length)
      throw new Error('unsupported-union');
    if (
      (checks.enum !== undefined || 'const' in checks) &&
      (types.includes('object') || types.includes('array'))
    )
      throw new Error('unsupported-enum');
    if (nullable && !types.includes('null')) types.push('null');
    const wireTypes = url ? types.filter((value) => value !== 'null') : types;
    if (!wireTypes.length) throw new Error('unsupported-serialization');
    if (
      (properties !== undefined ||
        required !== undefined ||
        additionalProperties !== undefined) &&
      !types.includes('object')
    )
      throw new Error('unsupported-schema');
    if (items !== undefined && !types.includes('array'))
      throw new Error('unsupported-schema');

    const atoms = wireTypes.map((type): Schema => {
      const result: Schema = { type };
      // An enum still constrains a nullable type; nullable never adds a value
      // excluded by that enum. The same holds for 3.1 const and type arrays.
      if (checks.enum !== undefined) result.enum = checks.enum;
      if ('const' in checks) result.const = checks.const;
      if (type === 'object') {
        const fields = Object.entries(properties ?? {}).map(([name, value]) => {
          this.checkName(name);
          return [name, this.source(value, depth + 1, url)];
        });
        for (const name of required ?? []) this.checkName(name);
        result.properties = Object.fromEntries(fields);
        result.required = required ?? [];
        result.additionalProperties = additionalProperties ?? true;
      } else if (type === 'array') {
        result.items = this.source(items, depth + 1, url);
      }
      applyChecks(type, checks, result);
      return result;
    });
    return union(atoms);
  }

  private close(schema: Schema): Schema {
    if (--this.expansions < 0) throw new Error('schema-budget');
    if (schema.oneOf) {
      // Counting already-closed branches would change oneOf: a value that
      // originally matched two open objects might then match only one.
      return {
        allOf: [
          schema,
          { anyOf: schema.oneOf.map((branch) => this.closeObject(branch)) },
        ],
      };
    }
    if (schema.anyOf)
      return { anyOf: schema.anyOf.map((branch) => this.closeObject(branch)) };
    if (schema.allOf) {
      const choices = this.choices(schema);
      const closed = choices.map((atoms) => {
        const bound = this.combine(atoms);
        return choices.length === 1 ? bound : intersection([...atoms, bound]);
      });
      return { allOf: [schema, union(closed)] };
    }
    if (schema.type === 'object') return this.combine([schema]);
    if (schema.type === 'array') {
      if (!schema.items || Array.isArray(schema.items))
        throw new Error('unsupported-schema');
      return { ...schema, items: this.closeObject(schema.items) };
    }
    return schema;
  }

  private closeObject(schema: Schema | boolean) {
    if (typeof schema === 'boolean') throw new Error('unsupported-schema');
    return this.close(schema);
  }

  // Expanding only composition at this value lets object fields from allOf
  // share one closed envelope. Nested properties are closed independently.
  private choices(schema: Schema): Schema[][] {
    if (--this.expansions < 0) throw new Error('schema-budget');
    if (schema.anyOf || schema.oneOf) {
      const branches = schema.anyOf ?? schema.oneOf ?? [];
      const choices = branches.flatMap((branch) => {
        if (typeof branch === 'boolean') throw new Error('unsupported-schema');
        return this.choices(branch);
      });
      if (choices.length > 64) throw new Error('schema-budget');
      return choices;
    }
    if (!schema.allOf) return [[schema]];
    let result: Schema[][] = [[]];
    for (const branch of schema.allOf) {
      if (typeof branch === 'boolean') throw new Error('unsupported-schema');
      const next = this.choices(branch);
      if (result.length * next.length > 64) throw new Error('schema-budget');
      result = result.flatMap((before) =>
        next.map((after) => [...before, ...after])
      );
    }
    return result;
  }

  private combine(atoms: Schema[]): Schema {
    const types = new Set(atoms.flatMap((atom) => atom.type ?? []));
    if (types.has('number') && types.has('integer')) types.delete('number');
    if (types.size > 1) throw new Error('unsupported-intersection');
    if (!types.has('object') && !types.has('array')) return intersection(atoms);
    const typed = atoms.filter((atom) => atom.type !== undefined);
    if (types.has('array')) {
      const items = typed.map((atom) => {
        if (
          !atom.items ||
          typeof atom.items === 'boolean' ||
          Array.isArray(atom.items)
        )
          throw new Error('unsupported-schema');
        return atom.items;
      });
      return { type: 'array', items: this.close(intersection(items)) };
    }
    const properties = new Map<string, Schema[]>();
    const required = new Set<string>();
    for (const atom of typed) {
      if (
        !Object.keys(atom.properties ?? {}).length &&
        !atom.required?.length &&
        atom.additionalProperties !== false
      )
        throw new Error('unbounded-object');
      for (const name of atom.required ?? []) required.add(name);
      for (const [name, property] of Object.entries(atom.properties ?? {})) {
        if (typeof property === 'boolean')
          throw new Error('unsupported-schema');
        const values = properties.get(name) ?? [];
        values.push(property);
        properties.set(name, values);
      }
    }
    if ([...required].some((name) => !properties.has(name)))
      throw new Error('unknown-required-field');
    return {
      type: 'object',
      properties: Object.fromEntries(
        [...properties].map(([name, values]) => [
          name,
          this.close(intersection(values)),
        ])
      ),
      required: [...properties.keys()].filter((name) => required.has(name)),
      additionalProperties: false,
    };
  }
}

function applyChecks(kind: string, checks: Schema, result: Schema) {
  if (kind === 'array') {
    if (checks.minItems !== undefined) result.minItems = checks.minItems;
    if (checks.maxItems !== undefined) result.maxItems = checks.maxItems;
  } else if (kind === 'string') {
    if (checks.minLength !== undefined) result.minLength = checks.minLength;
    if (checks.maxLength !== undefined) result.maxLength = checks.maxLength;
  } else if (kind === 'number' || kind === 'integer') {
    if (checks.minimum !== undefined) result.minimum = checks.minimum;
    if (checks.maximum !== undefined) result.maximum = checks.maximum;
  }
  if (checks.format !== undefined && kind !== 'null') {
    result.format = checks.format;
    applyFormat(kind, result);
  }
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

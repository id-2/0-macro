/**
 * Checks a card answer against the card's `answerSchema` before it leaves the
 * tab (contract 11, "A card answer"). Supports the JSON Schema subset a
 * manifest answer schema uses: `type` object, array, string, number, integer,
 * boolean; `properties`, `required`, `additionalProperties: false`; `items`,
 * `minItems`, `maxItems`, `uniqueItems`; `minLength`, `maxLength`, `pattern`;
 * `enum`; `minimum`, `maximum`. Any other keyword fails closed. The server
 * validates again: this check never replaces it.
 */
type Schema = Record<string, unknown>;

const KNOWN = new Set([
  'type',
  'properties',
  'required',
  'additionalProperties',
  'items',
  'minItems',
  'maxItems',
  'uniqueItems',
  'minLength',
  'maxLength',
  'pattern',
  'enum',
  'minimum',
  'maximum',
  'description',
  'title',
]);

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Canonical JSON: object keys sorted, no whitespace. */
export function canonicalJson(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(',')}]`;
  if (isObject(value)) {
    const keys = Object.keys(value).sort();
    return `{${keys.map((k) => `${JSON.stringify(k)}:${canonicalJson(value[k])}`).join(',')}}`;
  }
  return JSON.stringify(value) ?? 'null';
}

function typeMatches(type: unknown, value: unknown): boolean {
  switch (type) {
    case undefined:
      return true;
    case 'object':
      return isObject(value);
    case 'array':
      return Array.isArray(value);
    case 'string':
      return typeof value === 'string';
    case 'number':
      return typeof value === 'number' && Number.isFinite(value);
    case 'integer':
      return typeof value === 'number' && Number.isInteger(value);
    case 'boolean':
      return typeof value === 'boolean';
    default:
      return false;
  }
}

/** True when `value` satisfies `schema`. */
export function matchesAnswerSchema(
  schema: unknown,
  value: unknown,
  depth = 0
): boolean {
  if (!isObject(schema) || depth > 8) return false;
  for (const key of Object.keys(schema)) if (!KNOWN.has(key)) return false;
  const s = schema as Schema;
  if (!typeMatches(s.type, value)) return false;
  if (
    Array.isArray(s.enum) &&
    !s.enum.some((option) => canonicalJson(option) === canonicalJson(value))
  ) {
    return false;
  }
  if (typeof value === 'string') {
    if (typeof s.minLength === 'number' && value.length < s.minLength)
      return false;
    if (typeof s.maxLength === 'number' && value.length > s.maxLength)
      return false;
    if (
      typeof s.pattern === 'string' &&
      !new RegExp(s.pattern, 'u').test(value)
    )
      return false;
  }
  if (typeof value === 'number') {
    if (typeof s.minimum === 'number' && value < s.minimum) return false;
    if (typeof s.maximum === 'number' && value > s.maximum) return false;
  }
  if (Array.isArray(value)) {
    if (typeof s.minItems === 'number' && value.length < s.minItems)
      return false;
    if (typeof s.maxItems === 'number' && value.length > s.maxItems)
      return false;
    if (
      s.uniqueItems === true &&
      new Set(value.map(canonicalJson)).size !== value.length
    )
      return false;
    if (
      s.items !== undefined &&
      !value.every((item) => matchesAnswerSchema(s.items, item, depth + 1))
    ) {
      return false;
    }
  }
  if (isObject(value)) {
    const properties = isObject(s.properties) ? s.properties : {};
    const required = Array.isArray(s.required) ? s.required : [];
    if (!required.every((key) => typeof key === 'string' && key in value))
      return false;
    for (const [key, item] of Object.entries(value)) {
      if (key in properties) {
        if (!matchesAnswerSchema(properties[key], item, depth + 1))
          return false;
      } else if (s.additionalProperties === false) {
        return false;
      }
    }
  }
  return true;
}

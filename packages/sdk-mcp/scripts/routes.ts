import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import ts from 'typescript6';
import { z } from 'zod';
import { services } from '../../sdk/services';
import { sdkVerbs } from '../../sdk/src/utils/verbs';

const spec = z.object({
  paths: z.record(z.string(), z.record(z.string(), z.unknown())),
});
const operation = z.object({
  operationId: z.string().min(1),
  deprecated: z.boolean().optional(),
});
const verbs = new Set([
  'get',
  'put',
  'post',
  'delete',
  'patch',
  'head',
  'options',
  'trace',
]);

/** Keep the path as part of the key even when the spec repeats an operationId. */
export function httpRoutes(service: string, document: unknown) {
  const routes = [];
  for (const [path, item] of Object.entries(spec.parse(document).paths)) {
    if ('$ref' in item)
      throw new Error(`Unresolved path reference in ${service} ${path}`);
    for (const [verb, entry] of Object.entries(item)) {
      if (!verbs.has(verb)) continue;
      const { operationId, deprecated } = operation.parse(entry);
      routes.push({
        key: `${service} ${verb.toUpperCase()} ${path}`,
        service,
        operationId,
        deprecated: !!deprecated,
      });
    }
  }
  return routes;
}

export function readRoutes(sdkRoot: string) {
  const routes = services.flatMap((service) => {
    const file = join(sdkRoot, 'specs', `${service}.json`);
    return httpRoutes(service, JSON.parse(readFileSync(file, 'utf8')));
  });
  const byId = new Map<string, string[]>();
  for (const { key, service, operationId } of routes) {
    const name = `${service}.${operationId}`;
    const keys = byId.get(name) ?? [];
    keys.push(key);
    byId.set(name, keys);
  }
  return {
    routes,
    duplicateOperationIds: Object.fromEntries(
      [...byId].filter(([, entries]) => entries.length > 1)
    ),
  };
}

/** Read the generated client's default URL and verb. Never infer a route from a method name. */
export function generatedRoute(service: string, method: ts.MethodDeclaration) {
  const [statement] = method.body?.statements ?? [];
  if (!statement || !ts.isReturnStatement(statement)) return;
  const request = statement.expression;
  if (
    !request ||
    !ts.isCallExpression(request) ||
    !ts.isPropertyAccessExpression(request.expression)
  )
    return;
  const verb = request.expression.name.text;
  const [args] = request.arguments;
  if (!verbs.has(verb) || !args || !ts.isObjectLiteralExpression(args)) return;
  for (const property of args.properties) {
    if (
      ts.isPropertyAssignment(property) &&
      property.name.getText() === 'url' &&
      ts.isStringLiteral(property.initializer)
    ) {
      const client = `${service}.${method.name.getText()}`;
      return {
        key: `${service} ${verb.toUpperCase()} ${property.initializer.text}`,
        client,
        activity: sdkVerbs[client],
      };
    }
  }
}

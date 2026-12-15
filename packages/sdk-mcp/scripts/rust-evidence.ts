import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import type { ServiceSpec } from '../../sdk/services';

export type RustEvidence = {
  file: string;
  line: number;
  access: string[];
  responseShape?: { declared: 'String'; jsonType: string };
};
type Route = { key: string; service: string; operationId: string };

// Keep service provenance explicit. An identical path can be mounted by
// multiple services, and some inbound crates serve several routers.
const SOURCES: Partial<Record<ServiceSpec, string[]>> = {
  'agent-harness': [
    'services/agent_harness_service',
    'crates/ai/sessions/agent_session/inbound',
    'crates/ai/sessions/agent_harness/inbound',
    'crates/ai/code_mode/agent_code_mode/inbound',
  ],
  auth: [
    'services/authentication_service',
    'crates/accounts/teams/inbound',
    'crates/ai/teammates/team_agents/inbound',
    'crates/ai/teammates/hosted_runtimes/inbound',
  ],
  calendar: ['crates/calendar/calendar_scheduling/inbound'],
  cognition: [
    'services/agent_harness_service',
    'crates/integrations/connectors/inbound',
    'crates/comms/ai_chat/inbound',
  ],
  contacts: ['crates/comms/contacts/inbound'],
  email: [
    'services/email_service',
    'crates/email/email/inbound',
    'crates/ai/teammates/agent_mailbox/inbound',
  ],
  notification: [
    'services/notification_service',
    'crates/notifications/notification/inbound',
  ],
  properties: ['crates/databases/properties/inbound'],
  'scheduled-action': [
    'crates/ai/routines/scheduled_action/inbound',
    'crates/ai/suggestions/suggestions/inbound',
  ],
  search: ['crates/search/search_service/inbound'],
  storage: [
    'services/document_storage_service',
    'crates/documents/documents/inbound',
    'crates/entities/access/access_requests/inbound',
    'crates/comms/call/inbound',
    'crates/comms/channels/inbound',
    'crates/comms/channel_labels/inbound',
    'crates/comms/external_chat/inbound',
    'crates/comms/messages/inbound',
    'crates/databases/crm/inbound',
    'crates/databases/databases/inbound',
    'crates/databases/forms/inbound',
    'crates/projects/project/inbound',
    'crates/projects/time_tracking/inbound',
    'crates/ai/cloud_agents/bots/inbound',
    'crates/ai/cloud_agents/harnesses/inbound',
  ],
  unfurl: ['services/unfurl_service', 'crates/integrations/unfurl/inbound'],
};

function literalRoute(attributes: string) {
  // Only inspect the literal header, before nested params and responses.
  const header = attributes.split('(', 1)[0];
  if (!header || attributes.includes('context_path')) return;
  const [method, extraMethod] = header.matchAll(
    /(?:^|,)\s*(get|put|patch|post|delete|head|options)\s*(?=,|$)/g
  );
  const [path, extraPath] = header.matchAll(
    /(?:^|,)\s*path\s*=\s*"(\/[^"\\\n]*)"\s*(?=,|$)/g
  );
  const [id, extraId] = header.matchAll(
    /(?:^|,)\s*operation_id\s*=\s*"(\w+)"\s*(?=,|$)/g
  );
  if (
    !method?.[1] ||
    !path?.[1] ||
    !id?.[1] ||
    extraMethod ||
    extraPath ||
    extraId
  )
    return;

  return { route: `${method[1].toUpperCase()} ${path[1]}`, id: id[1] };
}

// A named JSON type may still serialize as a string (aliases, transparent
// wrappers or custom serializers). Flag the discrepancy for review only.
function responseShape(
  attributes: string,
  result: string
): RustEvidence['responseShape'] {
  const jsonType = /^\s*Result\s*<\s*Json\s*<\s*(\w+)\s*>\s*[,>]/.exec(
    result
  )?.[1];
  if (!jsonType || jsonType === 'String' || attributes.includes('/*')) return;
  const header = attributes.replace(/"(?:\\.|[^"\\])*"|\/\/[^\n]*/g, '');
  const responses = header.split(/\bresponses\s*\(/)[1];
  if (!responses) return;
  const [ok, duplicate] = responses.matchAll(
    /\(\s*status\s*=\s*200\s*,([^()]*)\)/g
  );
  if (!ok?.[1] || duplicate) return;
  if (/(?:^|,)\s*body\s*=\s*String\s*(?:,|$)/.test(ok[1]))
    return { declared: 'String', jsonType };
}

// Recognize only literal Utoipa declarations with an immediately following
// async handler. Unknown formats, implicit IDs and prefixed paths are skipped.
// This is evidence about source declarations, never a runtime authorization.
function* handlers(source: string) {
  const declarations = [...source.matchAll(/^#\[utoipa::path\(/gm)];
  for (const [i, start] of declarations.entries()) {
    const block = source.slice(
      start.index + start[0].length,
      declarations[i + 1]?.index
    );
    const end = block.indexOf(')]');
    if (end < 0) continue;
    const attributes = block.slice(0, end);
    const path = literalRoute(attributes);
    if (!path) continue;

    const following = block.slice(end + 2).replace(/\/\/[^\n]*/g, '');
    const declaration =
      /^\s*(?:#\[[^\n]*\]\s*)*(?:pub(?:\(crate\))?\s+)?async fn \w+\s*(?:<[^();]*>)?\s*\(([\s\S]*?)\)\s*->/.exec(
        following
      );
    if (!declaration) continue;
    const signature = declaration[1];
    if (
      signature === undefined ||
      signature.includes('/*') ||
      signature.includes(';')
    )
      continue;
    const access = new Set<string>();
    for (const level of signature.matchAll(
      /:\s*\w+Access(?:Level)?Extractor\s*<\s*(\w+AccessLevel)\s*[,>]/g
    )) {
      if (level[1]) access.add(level[1]);
    }
    yield {
      ...path,
      line: source.slice(0, start.index).split('\n').length,
      access: [...access].sort(),
      responseShape: responseShape(
        attributes,
        following.slice(declaration[0].length)
      ),
    };
  }
}

/** Empty access means no recognized typed level. Middleware and body checks are outside this scan. */
export function rustEvidence(
  sdkRoot: string,
  routes: readonly Route[]
): Map<string, RustEvidence> {
  const result = new Map<string, RustEvidence>();
  const requested = new Map<string, Route>();
  const ambiguous = new Set<string>();
  for (const route of routes) {
    if (requested.has(route.key)) ambiguous.add(route.key);
    requested.set(route.key, route);
  }
  const root = join(sdkRoot, '../..');
  const services = new Set(routes.map((r) => r.service));
  for (const [service, sources] of Object.entries(SOURCES)) {
    if (!services.has(service)) continue;
    for (const dir of sources) {
      const path = join(root, dir, 'src');
      if (!existsSync(path)) continue;
      for (const entry of readdirSync(path, {
        recursive: true,
        withFileTypes: true,
      })) {
        if (!entry.isFile() || !entry.name.endsWith('.rs')) continue;
        const sourcePath = join(entry.parentPath, entry.name);
        const file = relative(root, sourcePath).split(sep).join('/');
        if (/(^|\/)tests?(\/|\.rs$)/.test(file)) continue;
        const source = readFileSync(sourcePath, 'utf8');
        for (const { route, id, line, access, responseShape } of handlers(
          source
        )) {
          const key = `${service} ${route}`;
          const spec = requested.get(key);
          if (spec?.service !== service || spec.operationId !== id) continue;
          if (result.has(key)) ambiguous.add(key);
          result.set(key, {
            file,
            line,
            access,
            ...(responseShape && { responseShape }),
          });
        }
      }
    }
  }
  for (const key of ambiguous) result.delete(key);
  return result;
}

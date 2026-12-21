// Client-side read-only policy guard for `rox.connector.tencent-docs` (D29).
// Mirrors `crates/extension_packages/src/tencent_docs/policy.rs` and CONTRACT §20.

export type AccessMode = 'read-only' | 'read-write';
export type ToolClass = 'read' | 'write' | 'unknown';

export const READ_TOOLS: ReadonlySet<string> = new Set([
  'sheet.get',
  'sheet.list_rows',
  'doc.get',
  'doc.search',
]);

export const WRITE_TOOLS: ReadonlySet<string> = new Set([
  'sheet.update',
  'doc.update',
]);

export function classifyTool(toolName: string): ToolClass {
  if (READ_TOOLS.has(toolName)) return 'read';
  if (WRITE_TOOLS.has(toolName)) return 'write';
  return 'unknown';
}

export function checkToolAllowed(
  mode: AccessMode,
  toolName: string,
  fromUserClick = false
):
  | { ok: true }
  | {
      ok: false;
      code:
        | 'tencent-docs/read-only'
        | 'tencent-docs/unknown-tool'
        | 'permission_denied';
    } {
  const cls = classifyTool(toolName);
  if (cls === 'read') return { ok: true };
  if (cls === 'unknown')
    return { ok: false, code: 'tencent-docs/unknown-tool' };
  if (mode === 'read-only')
    return { ok: false, code: 'tencent-docs/read-only' };
  if (!fromUserClick) return { ok: false, code: 'permission_denied' };
  return { ok: true };
}

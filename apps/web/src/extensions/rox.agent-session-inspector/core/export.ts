// Scrubbed diagnostics JSON exporter for `rox.agent-session-inspector`.
// Runs a second defense-in-depth redaction pass over the serialized output
// so no secret marker can ever leak into export bytes.

import type { SessionInspection } from './model';
import { redactString } from './redact';

export interface DiagnosticsExport {
  readonly schemaVersion: '1';
  readonly packageId: 'rox.agent-session-inspector';
  readonly sessionId: string;
  readonly exportedAt: string;
  readonly redactions: number;
  readonly turns: SessionInspection['turns'];
  readonly statistics: SessionInspection['statistics'];
}

export function buildDiagnosticsExport(
  inspection: SessionInspection,
  exportedAt: string,
  extraPatterns: readonly RegExp[] = []
): string {
  const doc: DiagnosticsExport = {
    schemaVersion: '1',
    packageId: 'rox.agent-session-inspector',
    sessionId: inspection.sessionId,
    exportedAt,
    redactions: inspection.totalRedactions,
    turns: inspection.turns,
    statistics: inspection.statistics,
  };
  const json = JSON.stringify(doc, null, 2);
  // Defense-in-depth second pass over serialized bytes.
  return redactString(json, extraPatterns).text;
}

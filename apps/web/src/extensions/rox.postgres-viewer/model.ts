import type { Host } from '@rox-one/extension-sdk';

export const PACKAGE_ID = 'rox.postgres-viewer';
export const STORAGE_PREFIX = 'postgres-viewer/';
export const PGDMP_MAGIC = 'PGDMP';
export const DEFAULT_PAGE_SIZE = 50;
export const MAX_PAGE_SIZE = 500;
export const MAX_OFFSET = 1_000_000;
export const MAX_PAYLOAD_BYTES = 65_536;
export const MAX_SQL_BYTES = 8_192;

export type CellValue = string | number | boolean | null;
export type DumpFormat = 'custom-archive' | 'plain-sql' | 'unknown';

export interface ColumnStats {
  readonly nonNullCount: number;
  readonly nullCount: number;
  readonly distinctCount: number;
  readonly minValue?: string;
  readonly maxValue?: string;
}

export interface ColumnSchema {
  readonly name: string;
  readonly dataType: string;
  readonly nullable: boolean;
  readonly primaryKey: boolean;
  readonly defaultValue?: string;
  readonly stats?: ColumnStats;
}

export interface TableSchema {
  readonly name: string;
  readonly schemaName: string;
  readonly kind: 'table' | 'view';
  readonly rowCount: number | null;
  readonly columns: readonly ColumnSchema[];
}

export interface PostgresSnapshot {
  readonly documentId: string;
  readonly filename: string;
  readonly dumpFormat: DumpFormat;
  readonly pgVersion: string | null;
  readonly defaultSchema: string;
  readonly tables: readonly TableSchema[];
  readonly rowsByTable: Readonly<Record<string, readonly CellValue[][]>>;
}

export type LoadResult =
  | { readonly status: 'ok'; readonly snapshot: PostgresSnapshot }
  | { readonly status: 'permission_denied' }
  | {
      readonly status: 'unconfigured';
      readonly documentId?: string;
      readonly filename?: string;
    }
  | {
      readonly status: 'invalid';
      readonly documentId: string;
      readonly reason: string;
    };

export interface SqlValidationResult {
  readonly ok: boolean;
  readonly normalizedSql: string;
  readonly reason?: string;
}

export interface QueryPageResult {
  readonly status: 'ok' | 'empty' | 'error';
  readonly columns: readonly string[];
  readonly rows: readonly CellValue[][];
  readonly totalMatchedRows: number;
  readonly returnedRows: number;
  readonly limit: number;
  readonly offset: number;
  readonly hasMore: boolean;
  readonly truncatedByBytes: boolean;
  readonly error?: string;
}

export type SortDirection = 'asc' | 'desc';

const FORBIDDEN_KEYWORDS = new Set([
  'insert',
  'update',
  'delete',
  'drop',
  'alter',
  'create',
  'truncate',
  'replace',
  'merge',
  'upsert',
  'pragma',
  'attach',
  'detach',
  'copy',
  'grant',
  'revoke',
  'vacuum',
  'reindex',
  'analyze',
  'begin',
  'commit',
  'rollback',
  'savepoint',
  'release',
  'call',
  'exec',
  'execute',
  'prepare',
  'deallocate',
  'do',
  'set',
  'reset',
  'lock',
  'unlock',
  'comment',
  'explain',
  'load',
  'install',
  'export',
  'import',
  'into',
  'listen',
  'notify',
  'unlisten',
  'discard',
  'cluster',
  'refresh',
  'security',
  'pg_read_file',
  'pg_read_binary_file',
  'pg_ls_dir',
  'pg_execute_server_program',
  'lo_import',
  'lo_export',
  'dblink',
  'dblink_exec',
]);

const FORBIDDEN_IDENTIFIERS = new Set([
  'pg_read_file',
  'pg_read_binary_file',
  'pg_ls_dir',
  'pg_execute_server_program',
  'lo_import',
  'lo_export',
  'dblink',
  'dblink_exec',
]);

const encoder = new TextEncoder();

export function utf8ByteLength(value: string): number {
  return encoder.encode(value).length;
}

export function clampLimit(
  value: unknown,
  fallback = DEFAULT_PAGE_SIZE
): number {
  const num =
    typeof value === 'number' && Number.isFinite(value)
      ? Math.floor(value)
      : fallback;
  if (num < 1) return 1;
  if (num > MAX_PAGE_SIZE) return MAX_PAGE_SIZE;
  return num;
}

export function clampOffset(value: unknown): number {
  const num =
    typeof value === 'number' && Number.isFinite(value) ? Math.floor(value) : 0;
  if (num < 0) return 0;
  if (num > MAX_OFFSET) return MAX_OFFSET;
  return num;
}

export function hasPgDumpMagic(bytes: Uint8Array): boolean {
  if (bytes.length < PGDMP_MAGIC.length) return false;
  for (let i = 0; i < PGDMP_MAGIC.length; i += 1) {
    if (bytes[i] !== PGDMP_MAGIC.charCodeAt(i)) return false;
  }
  return true;
}

function unquoteIdent(raw: string): string {
  const trimmed = raw.trim();
  if (
    trimmed.length >= 2 &&
    ((trimmed.startsWith('"') && trimmed.endsWith('"')) ||
      (trimmed.startsWith('`') && trimmed.endsWith('`')))
  ) {
    const q = trimmed[0]!;
    return trimmed.slice(1, -1).replaceAll(q + q, q);
  }
  return trimmed;
}

function splitTopLevelCommas(expr: string): string[] {
  const parts: string[] = [];
  let current = '';
  let depth = 0;
  let inSingle = false;
  let inDouble = false;
  for (let i = 0; i < expr.length; i += 1) {
    const ch = expr[i]!;
    if (inSingle) {
      current += ch;
      if (ch === "'" && expr[i + 1] === "'") {
        current += expr[i + 1];
        i += 1;
      } else if (ch === "'") inSingle = false;
      continue;
    }
    if (inDouble) {
      current += ch;
      if (ch === '"') inDouble = false;
      continue;
    }
    if (ch === "'") inSingle = true;
    else if (ch === '"') inDouble = true;
    else if (ch === '(') depth += 1;
    else if (ch === ')' && depth > 0) depth -= 1;
    else if (ch === ',' && depth === 0) {
      parts.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

/**
 * Extracts CREATE TABLE schema metadata from a plain-text PostgreSQL dump
 * without executing any DDL or DML.
 */
export function parsePlainSqlDump(
  documentId: string,
  filename: string,
  sqlText: string
): PostgresSnapshot {
  const versionMatch =
    sqlText.match(/PostgreSQL database version\s+([0-9.]+)/i) ??
    sqlText.match(/Dumped from database version\s+([0-9.]+)/i);
  const tables: TableSchema[] = [];
  const createRegex =
    /CREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?((?:"?[A-Za-z0-9_]+"?\.)?"?[A-Za-z0-9_]+"?)\s*\(/gi;

  for (const match of sqlText.matchAll(createRegex)) {
    const rawName = match[1]!;
    const openParenIdx = (match.index ?? 0) + match[0].length - 1;
    let depth = 0;
    let closeParenIdx = -1;
    let inSingle = false;
    for (let i = openParenIdx; i < sqlText.length; i += 1) {
      const ch = sqlText[i]!;
      if (inSingle) {
        if (ch === "'" && sqlText[i + 1] === "'") i += 1;
        else if (ch === "'") inSingle = false;
        continue;
      }
      if (ch === "'") inSingle = true;
      else if (ch === '(') depth += 1;
      else if (ch === ')') {
        depth -= 1;
        if (depth === 0) {
          closeParenIdx = i;
          break;
        }
      }
    }
    if (closeParenIdx < 0) continue;

    const body = sqlText.slice(openParenIdx + 1, closeParenIdx);
    const segments = rawName.split('.');
    const tableName = unquoteIdent(segments[segments.length - 1]!);
    const schemaName =
      segments.length > 1 ? unquoteIdent(segments[0]!) : 'public';

    const columns: ColumnSchema[] = [];
    const primaryKeys = new Set<string>();

    for (const part of splitTopLevelCommas(body)) {
      const cleaned = part.replace(/--.*$/gm, '').trim();
      if (!cleaned) continue;
      const pkConstraint = cleaned.match(/^PRIMARY\s+KEY\s*\(([^)]+)\)/i);
      if (pkConstraint) {
        for (const keyCol of pkConstraint[1]!.split(',')) {
          primaryKeys.add(unquoteIdent(keyCol).toLowerCase());
        }
        continue;
      }
      if (/^(CONSTRAINT|UNIQUE|CHECK|FOREIGN|EXCLUDE)\b/i.test(cleaned)) {
        continue;
      }
      const colMatch = cleaned.match(/^("?[A-Za-z0-9_]+"?)\s+(.+)$/s);
      if (!colMatch) continue;
      const colName = unquoteIdent(colMatch[1]!);
      const rest = colMatch[2]!.trim();
      const typeMatch = rest.match(
        /^([A-Za-z0-9_]+(?:\s+varying|\s+precision|\s+with(?:out)?\s+time\s+zone)?(?:\s*\([^)]+\))?(?:\[\])*)/i
      );
      const dataType = typeMatch
        ? typeMatch[1]!.trim()
        : (rest.split(/\s+/)[0] ?? 'text');
      const defaultMatch = rest.match(/\bDEFAULT\s+([^\s,]+(?:\([^)]*\))?)/i);
      const isPk = /\bPRIMARY\s+KEY\b/i.test(rest);
      const isNotNull = isPk || /\bNOT\s+NULL\b/i.test(rest);
      columns.push({
        name: colName,
        dataType,
        nullable: !isNotNull,
        primaryKey: isPk,
        defaultValue: defaultMatch ? defaultMatch[1] : undefined,
      });
    }

    const finalColumns = columns.map((col) => ({
      ...col,
      primaryKey: col.primaryKey || primaryKeys.has(col.name.toLowerCase()),
      nullable: primaryKeys.has(col.name.toLowerCase()) ? false : col.nullable,
    }));

    tables.push({
      name: tableName,
      schemaName,
      kind: 'table',
      rowCount: null,
      columns: finalColumns,
    });
  }

  return {
    documentId,
    filename,
    dumpFormat: sqlText.startsWith(PGDMP_MAGIC)
      ? 'custom-archive'
      : tables.length > 0 || /PostgreSQL database dump/i.test(sqlText)
        ? 'plain-sql'
        : 'unknown',
    pgVersion: versionMatch ? versionMatch[1]! : null,
    defaultSchema: tables[0]?.schemaName ?? 'public',
    tables,
    rowsByTable: {},
  };
}

function toCellValue(value: unknown): CellValue {
  if (value === null || value === undefined) return null;
  if (typeof value === 'string' || typeof value === 'boolean') return value;
  if (typeof value === 'number')
    return Number.isFinite(value) ? value : String(value);
  return JSON.stringify(value);
}

export function computeColumnStats(
  rows: readonly CellValue[][],
  colIndex: number
): ColumnStats {
  let nonNullCount = 0;
  let nullCount = 0;
  const distinct = new Set<string>();
  let minNum: number | undefined;
  let maxNum: number | undefined;
  let allNumeric = true;
  let minStr: string | undefined;
  let maxStr: string | undefined;

  for (const row of rows) {
    const val = row[colIndex];
    if (val === null || val === undefined) {
      nullCount += 1;
      continue;
    }
    nonNullCount += 1;
    const str = String(val);
    distinct.add(str);
    if (typeof val === 'number' && Number.isFinite(val)) {
      if (minNum === undefined || val < minNum) minNum = val;
      if (maxNum === undefined || val > maxNum) maxNum = val;
    } else {
      allNumeric = false;
    }
    if (minStr === undefined || str < minStr) minStr = str;
    if (maxStr === undefined || str > maxStr) maxStr = str;
  }

  return {
    nonNullCount,
    nullCount,
    distinctCount: distinct.size,
    minValue:
      nonNullCount === 0
        ? undefined
        : allNumeric && minNum !== undefined
          ? String(minNum)
          : minStr,
    maxValue:
      nonNullCount === 0
        ? undefined
        : allNumeric && maxNum !== undefined
          ? String(maxNum)
          : maxStr,
  };
}

export function parseSnapshot(
  documentId: string,
  raw: unknown,
  fallbackFilename?: string
): PostgresSnapshot | null {
  if (typeof raw === 'string') {
    return parsePlainSqlDump(
      documentId,
      fallbackFilename ?? `${documentId}.sql`,
      raw
    );
  }
  if (!raw || typeof raw !== 'object') return null;
  const obj = raw as Record<string, unknown>;
  if (typeof obj.rawSql === 'string') {
    return parsePlainSqlDump(
      documentId,
      typeof obj.filename === 'string' && obj.filename.trim()
        ? obj.filename.trim()
        : (fallbackFilename ?? `${documentId}.sql`),
      obj.rawSql
    );
  }
  if (!Array.isArray(obj.tables)) return null;

  const rawRowsMap =
    obj.rowsByTable && typeof obj.rowsByTable === 'object'
      ? (obj.rowsByTable as Record<string, unknown>)
      : {};
  const rowsByTable: Record<string, CellValue[][]> = {};
  const tables: TableSchema[] = [];

  for (const entry of obj.tables) {
    if (!entry || typeof entry !== 'object') continue;
    const t = entry as Record<string, unknown>;
    if (typeof t.name !== 'string' || !t.name.trim()) continue;
    const name = t.name.trim();
    const schemaName =
      typeof t.schemaName === 'string' && t.schemaName.trim()
        ? t.schemaName.trim()
        : 'public';
    const rawCols = Array.isArray(t.columns) ? t.columns : [];
    const columns: ColumnSchema[] = rawCols
      .filter((c): c is Record<string, unknown> =>
        Boolean(c && typeof c === 'object')
      )
      .map((c) => ({
        name: typeof c.name === 'string' ? c.name : '',
        dataType: typeof c.dataType === 'string' ? c.dataType : 'text',
        nullable: c.nullable !== false,
        primaryKey: c.primaryKey === true,
        defaultValue:
          c.defaultValue !== undefined && c.defaultValue !== null
            ? String(c.defaultValue)
            : undefined,
      }))
      .filter((c) => c.name.length > 0);

    const rawRows = Array.isArray(rawRowsMap[name])
      ? (rawRowsMap[name] as unknown[])
      : [];
    const parsedRows: CellValue[][] = rawRows
      .filter(Array.isArray)
      .map((r) => r.slice(0, columns.length || r.length).map(toCellValue));
    if (parsedRows.length > 0) rowsByTable[name] = parsedRows;

    const enrichedCols = columns.map((col, idx) => ({
      ...col,
      stats:
        parsedRows.length > 0 ? computeColumnStats(parsedRows, idx) : undefined,
    }));

    tables.push({
      name,
      schemaName,
      kind: t.kind === 'view' ? 'view' : 'table',
      rowCount:
        typeof t.rowCount === 'number' && Number.isFinite(t.rowCount)
          ? t.rowCount
          : parsedRows.length > 0
            ? parsedRows.length
            : null,
      columns: enrichedCols,
    });
  }

  const dumpFormat: DumpFormat =
    obj.dumpFormat === 'custom-archive' || obj.dumpFormat === 'plain-sql'
      ? obj.dumpFormat
      : 'unknown';

  return {
    documentId,
    filename:
      typeof obj.filename === 'string' && obj.filename.trim()
        ? obj.filename.trim()
        : (fallbackFilename ?? `${documentId}.sql`),
    dumpFormat,
    pgVersion: typeof obj.pgVersion === 'string' ? obj.pgVersion : null,
    defaultSchema:
      typeof obj.defaultSchema === 'string' && obj.defaultSchema.trim()
        ? obj.defaultSchema.trim()
        : 'public',
    tables,
    rowsByTable,
  };
}

export async function loadPostgresSnapshot(
  host: Host,
  documentId?: string,
  fallbackFilename?: string
): Promise<LoadResult> {
  if (!host.permissions.has('documents.read')) {
    return { status: 'permission_denied' };
  }
  if (!documentId) {
    return { status: 'unconfigured' };
  }

  const stored = await host.storage.get<unknown>(
    `${STORAGE_PREFIX}snapshot/${documentId}`
  );
  if (stored?.value !== undefined) {
    const parsed = parseSnapshot(documentId, stored.value, fallbackFilename);
    if (parsed) return { status: 'ok', snapshot: parsed };
    return {
      status: 'invalid',
      documentId,
      reason: 'Stored PostgreSQL snapshot payload is malformed',
    };
  }

  if (host.data?.documents?.read) {
    try {
      const doc = await host.data.documents.read(documentId);
      if (!doc.markdown.trim()) {
        return { status: 'unconfigured', documentId, filename: doc.title };
      }
      const trimmed = doc.markdown.trim();
      if (trimmed.startsWith('{')) {
        const parsed = parseSnapshot(
          documentId,
          JSON.parse(trimmed) as unknown,
          doc.title
        );
        if (parsed) return { status: 'ok', snapshot: parsed };
      }
      return {
        status: 'ok',
        snapshot: parsePlainSqlDump(documentId, doc.title, doc.markdown),
      };
    } catch {
      return { status: 'unconfigured', documentId, filename: fallbackFilename };
    }
  }

  return { status: 'unconfigured', documentId, filename: fallbackFilename };
}

export function validateReadOnlySql(rawSql: string): SqlValidationResult {
  if (typeof rawSql !== 'string') {
    return { ok: false, normalizedSql: '', reason: 'SQL must be a string' };
  }
  const trimmed = rawSql.trim();
  if (!trimmed) {
    return { ok: false, normalizedSql: '', reason: 'SQL query is empty' };
  }
  if (utf8ByteLength(trimmed) > MAX_SQL_BYTES) {
    return {
      ok: false,
      normalizedSql: '',
      reason: `SQL exceeds ${MAX_SQL_BYTES} bytes`,
    };
  }
  for (let i = 0; i < trimmed.length; i += 1) {
    const code = trimmed.charCodeAt(i);
    if (
      code === 0 ||
      (code < 0x20 && code !== 0x09 && code !== 0x0a && code !== 0x0d)
    ) {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'SQL contains disallowed control characters',
      };
    }
  }

  const unquotedWords: string[] = [];
  let inSingle = false;
  let i = 0;
  while (i < trimmed.length) {
    const ch = trimmed[i]!;
    const next = trimmed[i + 1];
    if (inSingle) {
      if (ch === "'" && next === "'") {
        i += 2;
        continue;
      }
      if (ch === "'") inSingle = false;
      i += 1;
      continue;
    }
    if (ch === '\\') {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'psql backslash meta-commands are not allowed',
      };
    }
    if (ch === '$') {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'Dollar-quoted blocks and parameter tokens are not allowed',
      };
    }
    if (ch === '"') {
      i += 1;
      let ident = '';
      let closed = false;
      while (i < trimmed.length) {
        const qch = trimmed[i]!;
        if (qch === '"' && trimmed[i + 1] === '"') {
          ident += '"';
          i += 2;
          continue;
        }
        if (qch === '"') {
          closed = true;
          i += 1;
          break;
        }
        ident += qch;
        i += 1;
      }
      if (!closed) {
        return {
          ok: false,
          normalizedSql: '',
          reason: 'Unterminated quoted identifier',
        };
      }
      if (FORBIDDEN_IDENTIFIERS.has(ident.toLowerCase())) {
        return {
          ok: false,
          normalizedSql: '',
          reason: `Disallowed PostgreSQL function: ${ident}`,
        };
      }
      continue;
    }
    if (ch === '-' && next === '-') {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'Line comments (--) are not allowed',
      };
    }
    if ((ch === '/' && next === '*') || (ch === '*' && next === '/')) {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'Block comments (/* */) are not allowed',
      };
    }
    if (ch === ';') {
      return {
        ok: false,
        normalizedSql: '',
        reason: 'Semicolons and multi-statement SQL are not allowed',
      };
    }
    if (ch === "'") {
      inSingle = true;
      i += 1;
      continue;
    }
    if (/[A-Za-z_]/.test(ch)) {
      let end = i + 1;
      while (end < trimmed.length && /[A-Za-z0-9_]/.test(trimmed[end]!))
        end += 1;
      unquotedWords.push(trimmed.slice(i, end).toLowerCase());
      i = end;
      continue;
    }
    i += 1;
  }

  if (inSingle) {
    return {
      ok: false,
      normalizedSql: '',
      reason: 'Unterminated quoted string literal',
    };
  }
  for (const word of unquotedWords) {
    if (FORBIDDEN_KEYWORDS.has(word)) {
      return {
        ok: false,
        normalizedSql: '',
        reason: `Disallowed SQL keyword: ${word.toUpperCase()}`,
      };
    }
  }
  const first = unquotedWords[0];
  if (first !== 'select' && first !== 'with') {
    return {
      ok: false,
      normalizedSql: '',
      reason: 'Only single SELECT or WITH queries are allowed',
    };
  }
  return { ok: true, normalizedSql: trimmed };
}

export function sortRows(
  rows: readonly CellValue[][],
  columnIndex: number,
  direction: SortDirection
): CellValue[][] {
  if (columnIndex < 0) return rows.map((r) => [...r]);
  const copy = rows.map((r) => [...r]);
  copy.sort((a, b) => {
    const av = a[columnIndex];
    const bv = b[columnIndex];
    if (av === null || av === undefined)
      return bv === null || bv === undefined ? 0 : 1;
    if (bv === null || bv === undefined) return -1;
    let cmp = 0;
    if (typeof av === 'number' && typeof bv === 'number') cmp = av - bv;
    else if (typeof av === 'boolean' && typeof bv === 'boolean')
      cmp = Number(av) - Number(bv);
    else cmp = String(av).localeCompare(String(bv));
    return direction === 'asc' ? cmp : -cmp;
  });
  return copy;
}

export function paginateWithByteCap(
  columns: readonly string[],
  matchedRows: readonly CellValue[][],
  rawLimit: unknown,
  rawOffset: unknown,
  maxBytes = MAX_PAYLOAD_BYTES
): QueryPageResult {
  const limit = clampLimit(rawLimit);
  const offset = clampOffset(rawOffset);
  const selected: CellValue[][] = [
    ...matchedRows.slice(offset, offset + limit),
  ];
  const totalMatchedRows = matchedRows.length;
  let truncatedByBytes = false;

  while (selected.length > 0) {
    const env = {
      status: 'ok',
      columns,
      rows: selected,
      totalMatchedRows,
      returnedRows: selected.length,
      limit,
      offset,
      hasMore: offset + selected.length < totalMatchedRows,
      truncatedByBytes,
    };
    if (utf8ByteLength(JSON.stringify(env)) <= maxBytes) break;
    selected.pop();
    truncatedByBytes = true;
  }

  return {
    status: selected.length > 0 ? 'ok' : 'empty',
    columns,
    rows: selected,
    totalMatchedRows,
    returnedRows: selected.length,
    limit,
    offset,
    hasMore: offset + selected.length < totalMatchedRows,
    truncatedByBytes,
  };
}

function parseSqlLiteral(raw: string): CellValue {
  const t = raw.trim();
  if (t.length >= 2 && t.startsWith("'") && t.endsWith("'")) {
    return t.slice(1, -1).replaceAll("''", "'");
  }
  if (/^true$/i.test(t)) return true;
  if (/^false$/i.test(t)) return false;
  if (/^null$/i.test(t)) return null;
  const num = Number(t);
  return Number.isFinite(num) && t !== '' ? num : t;
}

function likeMatch(value: string, pattern: string): boolean {
  const v = value.toLowerCase();
  const p = pattern.toLowerCase();
  let vi = 0;
  let pi = 0;
  let starIdx = -1;
  let matchIdx = 0;
  while (vi < v.length) {
    if (pi < p.length && (p[pi] === '_' || p[pi] === v[vi])) {
      vi += 1;
      pi += 1;
    } else if (pi < p.length && p[pi] === '%') {
      starIdx = pi;
      matchIdx = vi;
      pi += 1;
    } else if (starIdx !== -1) {
      pi = starIdx + 1;
      matchIdx += 1;
      vi = matchIdx;
    } else {
      return false;
    }
  }
  while (pi < p.length && p[pi] === '%') pi += 1;
  return pi === p.length;
}

function matchesCondition(
  row: readonly CellValue[],
  colNames: readonly string[],
  condition: string
): boolean | null {
  const isNullMatch = condition.match(
    /^([A-Za-z0-9_."]+)\s+IS\s+(NOT\s+)?NULL$/i
  );
  if (isNullMatch) {
    const colIdx = colNames.findIndex(
      (c) => c.toLowerCase() === unquoteIdent(isNullMatch[1]!).toLowerCase()
    );
    if (colIdx < 0) return null;
    const isNull = row[colIdx] === null || row[colIdx] === undefined;
    return isNullMatch[2] ? !isNull : isNull;
  }
  const opMatch = condition.match(
    /^([A-Za-z0-9_."]+)\s*(=|!=|<>|<=|>=|<|>|\bLIKE\b)\s*(.+)$/i
  );
  if (!opMatch) return null;
  const colIdx = colNames.findIndex(
    (c) => c.toLowerCase() === unquoteIdent(opMatch[1]!).toLowerCase()
  );
  if (colIdx < 0) return null;
  const cell = row[colIdx] ?? null;
  const op = opMatch[2]!.toUpperCase();
  const rhs = parseSqlLiteral(opMatch[3]!);

  if (op === 'LIKE') {
    if (cell === null || rhs === null) return false;
    return likeMatch(String(cell), String(rhs));
  }
  if (cell === null || rhs === null) {
    return op === '!=' || op === '<>' ? cell !== rhs : false;
  }
  const cmp =
    typeof cell === 'number' && typeof rhs === 'number'
      ? cell - rhs
      : String(cell).localeCompare(String(rhs));
  if (op === '=') return cmp === 0;
  if (op === '!=' || op === '<>') return cmp !== 0;
  if (op === '<') return cmp < 0;
  if (op === '<=') return cmp <= 0;
  if (op === '>') return cmp > 0;
  if (op === '>=') return cmp >= 0;
  return null;
}

export function executeReadOnlySelect(
  snapshot: PostgresSnapshot,
  rawSql: string,
  rawLimit?: unknown,
  rawOffset?: unknown
): QueryPageResult {
  const validation = validateReadOnlySql(rawSql);
  if (!validation.ok) {
    return {
      status: 'error',
      columns: [],
      rows: [],
      totalMatchedRows: 0,
      returnedRows: 0,
      limit: clampLimit(rawLimit),
      offset: clampOffset(rawOffset),
      hasMore: false,
      truncatedByBytes: false,
      error: validation.reason,
    };
  }
  const match = validation.normalizedSql.match(
    /^SELECT\s+([\s\S]+?)\s+FROM\s+((?:[A-Za-z0-9_"]+\.)?[A-Za-z0-9_"]+)(?:\s+WHERE\s+([\s\S]+?))?(?:\s+ORDER\s+BY\s+([A-Za-z0-9_"]+)(?:\s+(ASC|DESC))?)?(?:\s+LIMIT\s+(\d+))?(?:\s+OFFSET\s+(\d+))?$/i
  );
  if (!match) {
    return {
      status: 'error',
      columns: [],
      rows: [],
      totalMatchedRows: 0,
      returnedRows: 0,
      limit: clampLimit(rawLimit),
      offset: clampOffset(rawOffset),
      hasMore: false,
      truncatedByBytes: false,
      error: 'Unsupported query shape for local snapshot evaluator',
    };
  }

  const [
    ,
    rawProjection,
    rawTableRef,
    rawWhere,
    rawOrderCol,
    rawOrderDir,
    sqlLimit,
    sqlOffset,
  ] = match;
  const tableSegments = rawTableRef!.split('.');
  const tableName = unquoteIdent(tableSegments[tableSegments.length - 1]!);
  const table = snapshot.tables.find(
    (t) => t.name.toLowerCase() === tableName.toLowerCase()
  );
  if (!table) {
    return {
      status: 'error',
      columns: [],
      rows: [],
      totalMatchedRows: 0,
      returnedRows: 0,
      limit: clampLimit(rawLimit),
      offset: clampOffset(rawOffset),
      hasMore: false,
      truncatedByBytes: false,
      error: `Table not found: ${tableName}`,
    };
  }

  const sourceCols = table.columns.map((c) => c.name);
  let rows = [...(snapshot.rowsByTable[table.name] ?? [])];

  if (rawWhere?.trim()) {
    const clauses = rawWhere
      .split(/\s+AND\s+/i)
      .map((s) => s.trim())
      .filter(Boolean);
    const filtered: CellValue[][] = [];
    for (const row of rows) {
      let keep = true;
      for (const clause of clauses) {
        const res = matchesCondition(row, sourceCols, clause);
        if (res === null) {
          return {
            status: 'error',
            columns: [],
            rows: [],
            totalMatchedRows: 0,
            returnedRows: 0,
            limit: clampLimit(rawLimit),
            offset: clampOffset(rawOffset),
            hasMore: false,
            truncatedByBytes: false,
            error: `Unsupported WHERE predicate: ${clause}`,
          };
        }
        if (!res) {
          keep = false;
          break;
        }
      }
      if (keep) filtered.push(row);
    }
    rows = filtered;
  }

  if (rawOrderCol) {
    const orderIdx = sourceCols.findIndex(
      (c) => c.toLowerCase() === unquoteIdent(rawOrderCol).toLowerCase()
    );
    if (orderIdx < 0) {
      return {
        status: 'error',
        columns: [],
        rows: [],
        totalMatchedRows: 0,
        returnedRows: 0,
        limit: clampLimit(rawLimit),
        offset: clampOffset(rawOffset),
        hasMore: false,
        truncatedByBytes: false,
        error: `Unknown ORDER BY column: ${rawOrderCol}`,
      };
    }
    rows = sortRows(
      rows,
      orderIdx,
      rawOrderDir?.toLowerCase() === 'desc' ? 'desc' : 'asc'
    );
  }

  let outputCols: string[] = [];
  let projectedRows: CellValue[][] = [];
  if (rawProjection!.trim() === '*') {
    outputCols = [...sourceCols];
    projectedRows = rows;
  } else {
    const indices: number[] = [];
    for (const item of splitTopLevelCommas(rawProjection!)) {
      const aliasMatch = item.match(
        /^([A-Za-z0-9_"]+)(?:\s+AS\s+([A-Za-z0-9_"]+))?$/i
      );
      if (!aliasMatch) {
        return {
          status: 'error',
          columns: [],
          rows: [],
          totalMatchedRows: 0,
          returnedRows: 0,
          limit: clampLimit(rawLimit),
          offset: clampOffset(rawOffset),
          hasMore: false,
          truncatedByBytes: false,
          error: `Unsupported projection expression: ${item}`,
        };
      }
      const colName = unquoteIdent(aliasMatch[1]!);
      const colIdx = sourceCols.findIndex(
        (c) => c.toLowerCase() === colName.toLowerCase()
      );
      if (colIdx < 0) {
        return {
          status: 'error',
          columns: [],
          rows: [],
          totalMatchedRows: 0,
          returnedRows: 0,
          limit: clampLimit(rawLimit),
          offset: clampOffset(rawOffset),
          hasMore: false,
          truncatedByBytes: false,
          error: `Unknown column: ${colName}`,
        };
      }
      indices.push(colIdx);
      outputCols.push(
        aliasMatch[2] ? unquoteIdent(aliasMatch[2]) : sourceCols[colIdx]!
      );
    }
    projectedRows = rows.map((row) => indices.map((idx) => row[idx] ?? null));
  }

  const effectiveLimit =
    sqlLimit !== undefined
      ? Math.min(clampLimit(Number(sqlLimit)), clampLimit(rawLimit))
      : clampLimit(rawLimit);
  const effectiveOffset =
    sqlOffset !== undefined
      ? clampOffset(Number(sqlOffset))
      : clampOffset(rawOffset);

  return paginateWithByteCap(
    outputCols,
    projectedRows,
    effectiveLimit,
    effectiveOffset
  );
}

export function neutralizeCsvFormula(raw: string): string {
  if (!raw) return '';
  const first = raw[0]!;
  if (
    first === '=' ||
    first === '+' ||
    first === '-' ||
    first === '@' ||
    first === '\t' ||
    first === '\r'
  ) {
    return `'${raw}`;
  }
  const trimmedStart = raw.trimStart();
  if (
    trimmedStart.length > 0 &&
    (trimmedStart[0] === '=' ||
      trimmedStart[0] === '+' ||
      trimmedStart[0] === '-' ||
      trimmedStart[0] === '@')
  ) {
    return `'${raw}`;
  }
  return raw;
}

function escapeCsvCell(value: CellValue): string {
  if (value === null || value === undefined) return '';
  const asText =
    typeof value === 'number' || typeof value === 'boolean'
      ? String(value)
      : neutralizeCsvFormula(value);
  if (/[",\r\n]/.test(asText) || asText.startsWith("'")) {
    return `"${asText.replaceAll('"', '""')}"`;
  }
  return asText;
}

export function formatRowsAsCsv(
  columns: readonly string[],
  rows: readonly CellValue[][]
): string {
  const header = columns.map((col) => escapeCsvCell(col)).join(',');
  const lines = rows.map((row) =>
    columns.map((_, idx) => escapeCsvCell(row[idx] ?? null)).join(',')
  );
  return [header, ...lines].join('\n');
}

export function formatRowsAsJson(
  columns: readonly string[],
  rows: readonly CellValue[][]
): string {
  const objects = rows.map((row) => {
    const record: Record<string, CellValue> = {};
    for (let i = 0; i < columns.length; i += 1) {
      record[columns[i]!] = row[i] ?? null;
    }
    return record;
  });
  return JSON.stringify(objects, null, 2);
}

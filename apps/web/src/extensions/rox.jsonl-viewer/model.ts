import type { Host } from '@rox-one/extension-sdk';

export const PACKAGE_ID = 'rox.jsonl-viewer';
export const STORAGE_PREFIX = 'jsonl-viewer/';
export const DEFAULT_TABLE_NAME = 'records';
export const DEFAULT_PAGE_SIZE = 50;
export const MAX_PAGE_SIZE = 500;
export const MAX_OFFSET = 1_000_000;
export const MAX_PAYLOAD_BYTES = 65_536;
export const MAX_SQL_BYTES = 8_192;
export const MAX_MALFORMED_SAMPLES = 20;

export type CellValue = string | number | boolean | null;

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
  readonly stats?: ColumnStats;
}

export interface TableSchema {
  readonly name: string;
  readonly kind: 'stream';
  readonly rowCount: number;
  readonly columns: readonly ColumnSchema[];
}

export interface JsonlSnapshot {
  readonly documentId: string;
  readonly filename: string;
  readonly lineCount: number;
  readonly validLineCount: number;
  readonly malformedLineCount: number;
  readonly malformedLineNumbers: readonly number[];
  readonly tables: readonly TableSchema[];
  readonly rowsByTable: Readonly<Record<string, readonly CellValue[][]>>;
}

export type LoadResult =
  | { readonly status: 'ok'; readonly snapshot: JsonlSnapshot }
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
  'read_json',
  'read_ndjson',
  'read_csv',
  'load_file',
]);

const FORBIDDEN_IDENTIFIERS = new Set([
  'read_json',
  'read_ndjson',
  'read_csv',
  'load_file',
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

function inferValueKind(value: unknown): string {
  if (value === null || value === undefined) return 'null';
  if (Array.isArray(value)) return 'array';
  if (typeof value === 'object') return 'object';
  return typeof value;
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

/** Parses real JSONL/NDJSON text, inferring field types and tracking malformed lines. */
export function parseJsonlText(
  documentId: string,
  filename: string,
  text: string,
  tableName = DEFAULT_TABLE_NAME
): JsonlSnapshot {
  const rawLines = text.split(/\r?\n/);
  const parsedRecords: Record<string, unknown>[] = [];
  const columnOrder: string[] = [];
  const columnSeen = new Set<string>();
  const columnTypes = new Map<string, Set<string>>();
  let lineCount = 0;
  let malformedLineCount = 0;
  const malformedLineNumbers: number[] = [];

  for (let i = 0; i < rawLines.length; i += 1) {
    const line = rawLines[i]!.trim();
    if (!line) continue;
    lineCount += 1;
    try {
      const value = JSON.parse(line) as unknown;
      const record: Record<string, unknown> =
        value !== null && typeof value === 'object' && !Array.isArray(value)
          ? (value as Record<string, unknown>)
          : { value };
      parsedRecords.push(record);
      for (const [key, val] of Object.entries(record)) {
        if (!columnSeen.has(key)) {
          columnSeen.add(key);
          columnOrder.push(key);
          columnTypes.set(key, new Set());
        }
        columnTypes.get(key)!.add(inferValueKind(val));
      }
    } catch {
      malformedLineCount += 1;
      if (malformedLineNumbers.length < MAX_MALFORMED_SAMPLES) {
        malformedLineNumbers.push(i + 1);
      }
    }
  }

  const rows: CellValue[][] = parsedRecords.map((rec) =>
    columnOrder.map((col) => toCellValue(rec[col]))
  );

  const columns: ColumnSchema[] = columnOrder.map((name, idx) => {
    const kinds = [...(columnTypes.get(name) ?? new Set())];
    const nonNullKinds = kinds.filter((k) => k !== 'null');
    const dataType =
      nonNullKinds.length === 0
        ? 'null'
        : nonNullKinds.length === 1
          ? nonNullKinds[0]!
          : 'mixed';
    const stats = computeColumnStats(rows, idx);
    const nullable = kinds.includes('null') || stats.nullCount > 0;
    return { name, dataType, nullable, stats };
  });

  return {
    documentId,
    filename,
    lineCount,
    validLineCount: parsedRecords.length,
    malformedLineCount,
    malformedLineNumbers,
    tables: [
      {
        name: tableName,
        kind: 'stream',
        rowCount: rows.length,
        columns,
      },
    ],
    rowsByTable: {
      [tableName]: rows,
    },
  };
}

export async function loadJsonlSnapshot(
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
    if (typeof stored.value === 'string') {
      return {
        status: 'ok',
        snapshot: parseJsonlText(
          documentId,
          fallbackFilename ?? `${documentId}.jsonl`,
          stored.value
        ),
      };
    }
    if (stored.value && typeof stored.value === 'object') {
      const obj = stored.value as Record<string, unknown>;
      if (typeof obj.rawText === 'string') {
        return {
          status: 'ok',
          snapshot: parseJsonlText(
            documentId,
            typeof obj.filename === 'string' && obj.filename.trim()
              ? obj.filename.trim()
              : (fallbackFilename ?? `${documentId}.jsonl`),
            obj.rawText
          ),
        };
      }
      if (
        Array.isArray(obj.tables) &&
        obj.rowsByTable &&
        typeof obj.rowsByTable === 'object'
      ) {
        return {
          status: 'ok',
          snapshot: {
            documentId,
            filename:
              typeof obj.filename === 'string'
                ? obj.filename
                : (fallbackFilename ?? `${documentId}.jsonl`),
            lineCount: typeof obj.lineCount === 'number' ? obj.lineCount : 0,
            validLineCount:
              typeof obj.validLineCount === 'number' ? obj.validLineCount : 0,
            malformedLineCount:
              typeof obj.malformedLineCount === 'number'
                ? obj.malformedLineCount
                : 0,
            malformedLineNumbers: Array.isArray(obj.malformedLineNumbers)
              ? obj.malformedLineNumbers.filter(
                  (n): n is number => typeof n === 'number'
                )
              : [],
            tables: obj.tables as TableSchema[],
            rowsByTable: obj.rowsByTable as Record<string, CellValue[][]>,
          },
        };
      }
    }
    return {
      status: 'invalid',
      documentId,
      reason: 'Stored JSONL snapshot payload is malformed',
    };
  }

  if (host.data?.documents?.read) {
    try {
      const doc = await host.data.documents.read(documentId);
      if (!doc.markdown.trim()) {
        return { status: 'unconfigured', documentId, filename: doc.title };
      }
      return {
        status: 'ok',
        snapshot: parseJsonlText(documentId, doc.title, doc.markdown),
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
    if (ch === '"' || ch === '`') {
      const quote = ch;
      i += 1;
      let ident = '';
      let closed = false;
      while (i < trimmed.length) {
        const qch = trimmed[i]!;
        if (qch === quote && trimmed[i + 1] === quote) {
          ident += quote;
          i += 2;
          continue;
        }
        if (qch === quote) {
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
          reason: `Disallowed identifier: ${ident}`,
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
      while (end < trimmed.length && /[A-Za-z0-9_$]/.test(trimmed[end]!))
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

function splitTopLevelCommas(expr: string): string[] {
  const parts: string[] = [];
  let current = '';
  let inSingle = false;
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
    if (ch === "'") inSingle = true;
    else if (ch === ',') {
      parts.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

function matchesCondition(
  row: readonly CellValue[],
  colNames: readonly string[],
  condition: string
): boolean | null {
  const isNullMatch = condition.match(
    /^([A-Za-z0-9_."`]+)\s+IS\s+(NOT\s+)?NULL$/i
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
    /^([A-Za-z0-9_."`]+)\s*(=|!=|<>|<=|>=|<|>|\bLIKE\b)\s*(.+)$/i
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
  snapshot: JsonlSnapshot,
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
    /^SELECT\s+([\s\S]+?)\s+FROM\s+((?:[A-Za-z0-9_"`]+\.)?[A-Za-z0-9_"`]+)(?:\s+WHERE\s+([\s\S]+?))?(?:\s+ORDER\s+BY\s+([A-Za-z0-9_"`]+)(?:\s+(ASC|DESC))?)?(?:\s+LIMIT\s+(\d+))?(?:\s+OFFSET\s+(\d+))?$/i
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
        /^([A-Za-z0-9_"`]+)(?:\s+AS\s+([A-Za-z0-9_"`]+))?$/i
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

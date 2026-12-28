import { t } from '@app/lib/i18n';
import type { DatabaseSqlAnswer } from '@core/database-sql/answer';
import type { DatabaseSqlFailure } from '@core/database-sql/driver';
import type { RunError } from '@core/database-sql/generated/types';
import { type ResultError, ThrownResultError } from '@core/util/result';
import {
  type DatabaseQueryChart,
  type DatabaseQueryData,
  type DatabaseQueryDisplayMode,
  isDatabaseQueryChartMode,
  isDatabaseQueryDisplayMode,
  parseDatabaseQueryChart,
} from '@rox-one/lexical-core/nodes/databaseQueryData';
import { err, ok, type Result } from 'neverthrow';
import { match, P } from 'ts-pattern';
import { formatAnswerNumber } from './answer-format';

/**
 * What a document stores: a pointer to an immutable saved query plus its
 * presentation. An empty `queryId` is a draft that has not been saved yet.
 */
export type SavedQuestion = DatabaseQueryData;

/** A question being composed: its SQL in place of the saved query it becomes. */
export type QueryDefinition = Omit<DatabaseQueryData, 'queryId'> & {
  sql: string;
};

export type QuerySchema = {
  /** Undefined lets a document question discover its source automatically. */
  databaseId?: string;
  name: string;
  /** The current table is the default subject; the complete schema remains available. */
  focusTableId?: string;
  tables: {
    id: string;
    name: string;
    /** Every viewer has it, whatever database the schema describes. */
    platform?: true;
    sqlName: string;
    primaryKey?: string;
    columns: {
      name: string;
      sqlName: string;
      type: string;
      options: string[];
      multiple: boolean;
      relation?: {
        databaseId: string;
        tableId: string;
        writable: boolean;
      };
    }[];
  }[];
};

export type QueryProposal = {
  title?: string;
  sql: string;
  explanation: string;
  displayMode?: DatabaseQueryDisplayMode;
  chart?: DatabaseQueryChart;
  /** The model's chosen source; the query adapter verifies access before using it. */
  databaseId?: string;
  /** A verified complete schema, attached by the production query adapter. */
  source?: QuerySchema;
};
export type QueryAnswer = DatabaseSqlAnswer & {
  /**
   * Source metadata checked against the query's actual read dependencies by
   * its adapter; absent when the answer reads no database and none was chosen.
   */
  source?: QuerySchema;
};

/** Why a question has no answer. */
export type QueryFailure =
  | DatabaseSqlFailure
  /** Its saved query could not be loaded or saved. */
  | { kind: 'question'; error: ResultError }
  /** The databases it reads could not be loaded. */
  | { kind: 'databases'; error: ResultError }
  /** The assistant could not turn the question into a query, in its words. */
  | { kind: 'generation'; message: string }
  /** The question names a table the source no longer has. */
  | { kind: 'table-unavailable' }
  /** The question needs a database other than the one chosen. */
  | { kind: 'other-database' }
  /** The answer's source could not be matched to a database the viewer reads. */
  | { kind: 'unverified-source' }
  /** The answer reads several databases and names none of them as its own. */
  | { kind: 'ambiguous-source' };

/** A service's failure: the first of the errors it reported. */
export function serviceError(errors: readonly ResultError[]): ResultError {
  return (
    errors[0] ?? { code: 'UNKNOWN_ERROR', message: 'The service did not say.' }
  );
}

/** A query read's failure, thrown at the TanStack boundary with its codes. */
export function thrownServiceError(thrown: unknown): ResultError {
  return thrown instanceof ThrownResultError
    ? serviceError(thrown.errors)
    : {
        code: 'UNKNOWN_ERROR',
        message: thrown instanceof Error ? thrown.message : String(thrown),
      };
}

export function generationFailure(message: string): QueryFailure {
  return { kind: 'generation', message };
}

/** The assistant could not be reached or refused; its transport words stay out. */
export function assistantFailure(code: string): QueryFailure {
  return generationFailure(
    code === 'NETWORK_ERROR'
      ? t('databaseAnswers.offline')
      : t('databaseAnswers.assistantFailed')
  );
}

/**
 * A schema name as it appears in the SQL text — `sqlName` arrives from the
 * API already double-quoted, e.g. `"Guest List"` — reduced to the plain name
 * completion offers and results carry.
 */
export function unquoteIdentifier(sqlName: string): string {
  // A table's SQL name is qualified (`"Database"."Table"`); the last quoted
  // segment is the table's own name.
  const own = sqlName.endsWith('"') ? lastQuotedSegment(sqlName) : sqlName;
  return own.startsWith('"') && own.endsWith('"')
    ? own.slice(1, -1).replaceAll('""', '"')
    : own;
}

function lastQuotedSegment(sqlName: string): string {
  let end = sqlName.length - 1;
  let start = end - 1;
  while (start >= 0) {
    if (sqlName[start] === '"') {
      if (sqlName[start - 1] === '"') {
        start -= 2;
        continue;
      }
      break;
    }
    start -= 1;
  }
  return start >= 0 ? sqlName.slice(start, end + 1) : sqlName;
}

export function queryFocusTable(schema: QuerySchema) {
  return schema.focusTableId
    ? schema.tables.find((table) => table.id === schema.focusTableId)
    : schema.tables[0];
}

export function isScalarAnswer(answer: QueryAnswer | undefined): boolean {
  return !!answer && answer.columns.length === 1 && answer.rows.length === 1;
}

export function formatQueryValue(value: number | null | undefined): string {
  if (value === null || value === undefined) return '—';
  return formatAnswerNumber(value, { maximumFractionDigits: 6 });
}

/** An early affordance, not a security boundary: the engine refuses a write when it runs. */
export function looksLikeReadQuery(sql: string): boolean {
  const start = sql
    .replace(/^(?:\s|--[^\n]*(?:\n|$)|\/\*[\s\S]*?\*\/)+/, '')
    .trimStart();
  return /^SELECT\b/i.test(start);
}

/** The engine's word for what a column holds, in the interface language. */
function columnKind(kind: string): string {
  return match(kind)
    .with('text', () => t('databaseAnswers.kindText'))
    .with('link', () => t('databaseAnswers.kindLink'))
    .with('number', () => t('databaseAnswers.kindNumber'))
    .with('checkbox', () => t('databaseAnswers.kindCheckbox'))
    .with('date', () => t('databaseAnswers.kindDate'))
    .with('date range', () => t('databaseAnswers.kindDateRange'))
    .with('select', () => t('databaseAnswers.kindSelect'))
    .with('entity', () => t('databaseAnswers.kindEntity'))
    .otherwise(() => kind);
}

/** An engine refusal in the reader's terms rather than the statement's. */
function engineErrorMessage(error: RunError): string {
  return match(error)
    .returnType<string>()
    .with({ stage: 'resolve', kind: 'unknownColumn' }, ({ name }) =>
      t('databaseAnswers.unknownColumn', { name })
    )
    .with({ stage: 'resolve', kind: 'unknownTable' }, ({ name }) =>
      t('databaseAnswers.unknownTable', { name })
    )
    .with({ stage: 'resolve', kind: 'ambiguousTable' }, ({ name }) =>
      t('databaseAnswers.ambiguousTable', { name })
    )
    .with({ stage: 'resolve', kind: 'unknownOption' }, ({ label, column }) =>
      t('databaseAnswers.notAnOption', { label, column })
    )
    .with({ stage: 'resolve', kind: 'typeMismatch' }, ({ column, expected }) =>
      t('databaseAnswers.typeMismatch', { column, kind: columnKind(expected) })
    )
    .with(
      {
        stage: 'resolve',
        kind: P.union(
          'operatorNotSupported',
          'hasOnSingleValued',
          'equalityOnMultiValued',
          'compareToNull',
          'aggregateNotSupported',
          'listOnSingleValued',
          'listInComparison'
        ),
      },
      ({ column }) => t('databaseAnswers.unsupportedUse', { column })
    )
    .with({ stage: 'resolve', kind: 'readOnlyTable' }, () =>
      t('databaseAnswers.readOnlyTable')
    )
    .with({ stage: 'tooManyRows' }, () => t('databaseAnswers.tooManyRecords'))
    .otherwise(() => t('databaseAnswers.uncomputed'));
}

/**
 * What to tell a person when a question fails. With SQL hidden the
 * engine's own words, which quote the statement, become a plain line;
 * {@link queryFailureDetail} keeps them for the agent and the SQL-visible UI.
 */
export function queryErrorMessage(
  failure: QueryFailure,
  showSql: boolean
): string {
  return match(failure)
    .returnType<string>()
    .with({ kind: 'engine' }, ({ error, message }) =>
      showSql ? message : engineErrorMessage(error)
    )
    .with({ kind: 'crash' }, () => t('databaseAnswers.uncomputed'))
    .with({ kind: 'cancelled' }, () => t('databaseAnswers.cancelled'))
    .with({ kind: 'fetch' }, () => t('databaseAnswers.offline'))
    .with({ kind: 'rejected' }, ({ message }) =>
      showSql ? message : t('databaseAnswers.uncomputedNarrower')
    )
    .with({ kind: 'scope-changed' }, () => t('databaseAnswers.accessChanged'))
    .with({ kind: 'read-only' }, () =>
      showSql ? t('databaseAnswers.readOnlySql') : t('databaseAnswers.readOnly')
    )
    .with({ kind: 'question' }, ({ error }) =>
      match(error.code)
        .with('NOT_FOUND', () => t('databaseAnswers.questionGone'))
        .with('QUERY_TOO_LONG', () =>
          showSql
            ? t('databaseAnswers.sqlTooLong')
            : t('databaseAnswers.questionTooLong')
        )
        .with('NETWORK_ERROR', () => t('databaseAnswers.offline'))
        .otherwise(() => t('databaseAnswers.tryAgain'))
    )
    .with({ kind: 'databases' }, ({ error }) =>
      match(error.code)
        .with(P.union('NOT_FOUND', 'FORBIDDEN', 'GONE'), () =>
          t('databaseAnswers.tableGone')
        )
        .with('NETWORK_ERROR', () => t('databaseAnswers.offline'))
        .otherwise(() => t('databaseAnswers.tryAgain'))
    )
    .with({ kind: 'generation' }, ({ message }) => message)
    .with({ kind: 'table-unavailable' }, () => t('databaseAnswers.chooseTable'))
    .with({ kind: 'other-database' }, () => t('databaseAnswers.otherDatabase'))
    .with({ kind: 'unverified-source' }, () =>
      t('databaseAnswers.unverifiedSource')
    )
    .with({ kind: 'ambiguous-source' }, () =>
      t('databaseAnswers.ambiguousSource')
    )
    .exhaustive();
}

/** The failure in the engine's or the service's own words, when it has them. */
export function queryFailureDetail(failure: QueryFailure): string | undefined {
  return match(failure)
    .with(
      {
        kind: P.union('engine', 'crash', 'fetch', 'rejected', 'scope-changed'),
      },
      ({ message }) => message
    )
    .with(
      { kind: P.union('question', 'databases') },
      ({ error }) => error.message
    )
    .otherwise(() => undefined);
}

export function parseQueryProposal(
  value: unknown
): Result<QueryProposal, QueryFailure> {
  if (typeof value !== 'object' || value === null)
    return err(generationFailure(t('databaseAnswers.incompleteQuestion')));
  const record = value as Record<string, unknown>;
  if (record.answerable === false)
    return err(
      generationFailure(
        typeof record.explanation === 'string'
          ? record.explanation
          : t('databaseAnswers.unanswerable')
      )
    );
  if (
    typeof record.sql !== 'string' ||
    !record.sql.trim() ||
    typeof record.explanation !== 'string' ||
    !record.explanation.trim()
  ) {
    return err(generationFailure(t('databaseAnswers.incompleteQuestion')));
  }
  const sql = record.sql.trim().replace(/^```(?:sql)?\s*|\s*```$/g, '');
  if (!looksLikeReadQuery(sql))
    return err(generationFailure(t('databaseAnswers.askAboutData')));
  const displayMode = record.displayMode;
  if (displayMode !== undefined && !isDatabaseQueryDisplayMode(displayMode))
    return err(generationFailure(t('databaseAnswers.unsupportedDisplay')));
  const chart =
    record.chart === undefined || record.chart === null
      ? undefined
      : parseDatabaseQueryChart(record.chart);
  if (
    (record.chart != null && !chart) ||
    (isDatabaseQueryChartMode(displayMode) && !chart)
  )
    return err(generationFailure(t('databaseAnswers.incompleteChart')));
  return ok({
    sql,
    explanation: record.explanation.trim(),
    ...(typeof record.title === 'string' && record.title.trim()
      ? { title: record.title.trim().slice(0, 100) }
      : {}),
    ...(typeof record.databaseId === 'string' && record.databaseId.trim()
      ? { databaseId: record.databaseId.trim() }
      : {}),
    ...(displayMode ? { displayMode } : {}),
    ...(chart ? { chart } : {}),
  });
}

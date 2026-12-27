import type { ComponentProps } from '@rox-one/extension-sdk';
import {
  Badge,
  Button,
  Card,
  CodeMirror,
  EmptyStatePanel,
  Input,
  Select,
  SplitPanel,
  Surface,
  Tabs,
  toast,
} from '@rox-one/extension-sdk/ui';
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  clampLimit,
  DEFAULT_PAGE_SIZE,
  executeReadOnlySelect,
  formatRowsAsCsv,
  formatRowsAsJson,
  type LoadResult,
  loadSqliteSnapshot,
  paginateWithByteCap,
  type QueryPageResult,
  type SortDirection,
  sortRows,
  type TableSchema,
} from './model';

interface PageSizeOption {
  readonly value: string;
  readonly label: string;
}

const PAGE_SIZE_OPTIONS: readonly PageSizeOption[] = [
  { value: '25', label: '25' },
  { value: '50', label: '50' },
  { value: '100', label: '100' },
  { value: '250', label: '250' },
  { value: '500', label: '500' },
];

export function SqliteViewerPanel(props: ComponentProps): JSX.Element {
  const t = (key: string, values?: Record<string, string | number>) =>
    props.host.ui.t(key, values);

  const initialLimit = clampLimit(
    props.host.settings.get<number>('default-page-size'),
    DEFAULT_PAGE_SIZE
  );

  const [loadState, setLoadState] = createSignal<LoadResult>({
    status: 'unconfigured',
  });
  const [refreshTick, setRefreshTick] = createSignal(0);
  const [tableFilter, setTableFilter] = createSignal('');
  const [selectedTableName, setSelectedTableName] = createSignal<string | null>(
    null
  );
  const [activeTab, setActiveTab] = createSignal<'data' | 'schema' | 'query'>(
    'data'
  );
  const [pageSize, setPageSize] = createSignal(initialLimit);
  const [offset, setOffset] = createSignal(0);
  const [sortCol, setSortCol] = createSignal<number>(-1);
  const [sortDir, setSortDir] = createSignal<SortDirection>('asc');
  const [sqlText, setSqlText] = createSignal('');
  const [queryResult, setQueryResult] = createSignal<QueryPageResult | null>(
    null
  );
  const [exportPreview, setExportPreview] = createSignal<string | null>(null);

  createEffect(() => {
    refreshTick();
    const docId = props.target?.id;
    const title = props.target?.title;
    let cancelled = false;
    void loadSqliteSnapshot(props.host, docId, title).then((result) => {
      if (cancelled || props.host.context.signal.aborted) return;
      setLoadState(result);
      if (result.status === 'ok' && result.snapshot.tables.length > 0) {
        const current = selectedTableName();
        const stillExists =
          current !== null &&
          result.snapshot.tables.some((tbl) => tbl.name === current);
        if (!stillExists) {
          const first = result.snapshot.tables[0]!;
          setSelectedTableName(first.name);
          setSqlText(`SELECT * FROM ${first.name} LIMIT ${pageSize()}`);
          setOffset(0);
          setSortCol(-1);
        }
      }
    });
    return () => {
      cancelled = true;
    };
  });

  const snapshot = createMemo(() => {
    const state = loadState();
    return state.status === 'ok' ? state.snapshot : null;
  });

  const filteredTables = createMemo<readonly TableSchema[]>(() => {
    const snap = snapshot();
    if (!snap) return [];
    const needle = tableFilter().trim().toLowerCase();
    if (!needle) return snap.tables;
    return snap.tables.filter((tbl) => tbl.name.toLowerCase().includes(needle));
  });

  const selectedTable = createMemo<TableSchema | null>(() => {
    const snap = snapshot();
    if (!snap) return null;
    const name = selectedTableName();
    return (
      snap.tables.find((tbl) => tbl.name === name) ?? snap.tables[0] ?? null
    );
  });

  const activeDataPage = createMemo<QueryPageResult | null>(() => {
    const snap = snapshot();
    const tbl = selectedTable();
    if (!snap || !tbl) return null;
    const cols = tbl.columns.map((c) => c.name);
    const rawRows = snap.rowsByTable[tbl.name] ?? [];
    const ordered =
      sortCol() >= 0 ? sortRows(rawRows, sortCol(), sortDir()) : rawRows;
    return paginateWithByteCap(cols, ordered, pageSize(), offset());
  });

  const currentExportSource = createMemo(() => {
    if (activeTab() === 'query' && queryResult()?.status === 'ok') {
      return {
        columns: queryResult()!.columns,
        rows: queryResult()!.rows,
      };
    }
    const page = activeDataPage();
    if (page && page.rows.length > 0) {
      return { columns: page.columns, rows: page.rows };
    }
    return null;
  });

  const handleSort = (colIndex: number) => {
    if (sortCol() === colIndex) {
      setSortDir((prev) => (prev === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortCol(colIndex);
      setSortDir('asc');
    }
    setOffset(0);
  };

  const handleRunQuery = () => {
    const snap = snapshot();
    if (!snap) return;
    setQueryResult(executeReadOnlySelect(snap, sqlText(), pageSize(), 0));
  };

  const handleExport = (kind: 'csv' | 'json') => {
    const src = currentExportSource();
    if (!src) return;
    const text =
      kind === 'csv'
        ? formatRowsAsCsv(src.columns, src.rows)
        : formatRowsAsJson(src.columns, src.rows);
    setExportPreview(text);
    toast.success(
      t(kind === 'csv' ? 'toast_exported_csv' : 'toast_exported_json', {
        rows: src.rows.length,
      })
    );
  };

  const handleCopyExport = async () => {
    const text = exportPreview();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      toast.success(t('toast_copied'));
    } catch {
      toast.alert(t('toast_copy_failed'));
    }
  };

  const tabOptions = createMemo(() => [
    { value: 'data' as const, label: t('tab_data') },
    { value: 'schema' as const, label: t('tab_schema') },
    { value: 'query' as const, label: t('tab_query') },
  ]);

  const pageFrom = () => {
    const p = activeDataPage();
    if (!p || p.returnedRows === 0) return 0;
    return p.offset + 1;
  };

  const pageTo = () => {
    const p = activeDataPage();
    if (!p) return 0;
    return p.offset + p.returnedRows;
  };

  return (
    <SplitPanel.Root
      aria-label={t('panel_viewer')}
      data-testid="sqlite-viewer-root"
    >
      <SplitPanel.Header class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <h3 class="truncate text-sm font-medium text-ink">
            {t('panel_viewer')}
          </h3>
          <Badge variant="outline" size="xs">
            {t('badge_format')}
          </Badge>
          <Badge
            variant="success"
            size="xs"
            data-testid="sqlite-readonly-badge"
          >
            {t('badge_readonly')}
          </Badge>
          <Show when={snapshot()}>
            {(snap) => (
              <span
                class="truncate font-mono text-xs text-ink-muted"
                data-testid="sqlite-filename"
              >
                {snap().filename}
              </span>
            )}
          </Show>
        </div>
        <div class="flex shrink-0 items-center gap-1">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => setRefreshTick((n) => n + 1)}
          >
            {t('action_refresh')}
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={!currentExportSource()}
            onClick={() => handleExport('csv')}
          >
            {t('action_export_csv')}
          </Button>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={!currentExportSource()}
            onClick={() => handleExport('json')}
          >
            {t('action_export_json')}
          </Button>
        </div>
      </SplitPanel.Header>

      <SplitPanel.Body class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden p-2">
        <Show when={loadState().status === 'permission_denied'}>
          <EmptyStatePanel
            centered
            title={t('state_permission_required')}
            description={t('state_permission_description')}
          />
        </Show>

        <Show when={loadState().status === 'unconfigured'}>
          <EmptyStatePanel
            centered
            title={t('state_no_document')}
            description={t('state_no_document_description')}
          />
        </Show>

        <Show when={loadState().status === 'invalid'}>
          <EmptyStatePanel
            centered
            title={t('state_invalid_snapshot')}
            description={
              (loadState() as { status: 'invalid'; reason: string }).reason
            }
          />
        </Show>

        <Show when={snapshot()}>
          {(snap) => (
            <div class="grid min-h-0 flex-1 grid-cols-[minmax(11rem,15rem)_minmax(0,1fr)] gap-2">
              <Surface
                depth={1}
                class="flex min-h-0 flex-col gap-2 overflow-y-auto p-2"
              >
                <Input
                  type="search"
                  size="sm"
                  aria-label={t('label_filter_tables')}
                  placeholder={t('placeholder_filter_tables')}
                  value={tableFilter()}
                  onInput={(
                    event: InputEvent & { currentTarget: HTMLInputElement }
                  ) => setTableFilter(event.currentTarget.value)}
                />
                <div class="flex items-center justify-between text-xs text-ink-muted">
                  <span>{t('label_table_list')}</span>
                  <Badge variant="outline" size="xs">
                    {t('badge_tables_count', { count: snap().tables.length })}
                  </Badge>
                </div>
                <Show
                  when={filteredTables().length > 0}
                  fallback={
                    <p class="text-xs text-ink-muted">{t('state_no_tables')}</p>
                  }
                >
                  <div
                    class="flex flex-col gap-1"
                    role="list"
                    aria-label={t('label_table_list')}
                  >
                    <For each={filteredTables()}>
                      {(tbl) => (
                        <Button
                          type="button"
                          variant={
                            selectedTable()?.name === tbl.name
                              ? 'secondary'
                              : 'row'
                          }
                          size="sm"
                          fullWidth
                          class="justify-between text-left"
                          onClick={() => {
                            setSelectedTableName(tbl.name);
                            setOffset(0);
                            setSortCol(-1);
                            setSqlText(
                              `SELECT * FROM ${tbl.name} LIMIT ${pageSize()}`
                            );
                          }}
                        >
                          <span class="truncate font-mono text-xs text-ink">
                            {tbl.name}
                          </span>
                          <Show when={tbl.rowCount !== null}>
                            <Badge variant="outline" size="xs">
                              {String(tbl.rowCount)}
                            </Badge>
                          </Show>
                        </Button>
                      )}
                    </For>
                  </div>
                </Show>
              </Surface>

              <div class="flex min-h-0 min-w-0 flex-col gap-2 overflow-hidden">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <Tabs
                    aria-label={t('panel_viewer')}
                    options={tabOptions()}
                    value={activeTab()}
                    onChange={(next: string) => {
                      if (
                        next === 'data' ||
                        next === 'schema' ||
                        next === 'query'
                      ) {
                        setActiveTab(next);
                      }
                    }}
                    size="sm"
                  />
                  <div class="flex items-center gap-2">
                    <Select
                      options={PAGE_SIZE_OPTIONS}
                      optionValue="value"
                      optionTextValue="label"
                      value={
                        PAGE_SIZE_OPTIONS.find(
                          (opt) => opt.value === String(pageSize())
                        ) ?? PAGE_SIZE_OPTIONS[1]
                      }
                      aria-label={t('label_page_size')}
                      onChange={(opt: PageSizeOption | null) => {
                        if (opt) {
                          setPageSize(clampLimit(Number(opt.value)));
                          setOffset(0);
                        }
                      }}
                    />
                  </div>
                </div>

                <Show when={activeTab() === 'data' && activeDataPage()}>
                  {(page) => (
                    <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
                      <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-ink-muted">
                        <span data-testid="sqlite-page-summary">
                          {t('state_page_summary', {
                            from: pageFrom(),
                            to: pageTo(),
                            total: page().totalMatchedRows,
                          })}
                        </span>
                        <div class="flex items-center gap-2">
                          <Show when={page().truncatedByBytes}>
                            <Badge variant="outline" size="xs">
                              {t('badge_truncated')}
                            </Badge>
                          </Show>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={page().offset === 0}
                            onClick={() =>
                              setOffset(Math.max(0, page().offset - pageSize()))
                            }
                          >
                            {t('action_prev_page')}
                          </Button>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            disabled={!page().hasMore}
                            onClick={() =>
                              setOffset(page().offset + page().returnedRows)
                            }
                          >
                            {t('action_next_page')}
                          </Button>
                        </div>
                      </div>

                      <Show
                        when={page().rows.length > 0}
                        fallback={
                          <Card variant="outlined">
                            <Card.Body class="p-3 text-xs text-ink-muted">
                              {t('state_no_rows')}
                            </Card.Body>
                          </Card>
                        }
                      >
                        <div class="min-h-0 flex-1 overflow-auto rounded-md border border-edge-muted">
                          <table class="w-full border-collapse text-left text-xs">
                            <thead class="border-b border-edge-divider bg-control">
                              <tr>
                                <For each={page().columns}>
                                  {(col, idx) => (
                                    <th class="px-2 py-1.5 font-medium text-ink">
                                      <Button
                                        type="button"
                                        variant="ghost"
                                        size="xs"
                                        onClick={() => handleSort(idx())}
                                      >
                                        <span>{col}</span>
                                        <Show when={sortCol() === idx()}>
                                          <span class="text-ink-muted">
                                            {sortDir() === 'asc' ? ' ^' : ' v'}
                                          </span>
                                        </Show>
                                      </Button>
                                    </th>
                                  )}
                                </For>
                              </tr>
                            </thead>
                            <tbody>
                              <For each={page().rows}>
                                {(row) => (
                                  <tr class="border-b border-edge-divider last:border-b-0">
                                    <For each={page().columns}>
                                      {(_, idx) => (
                                        <td class="max-w-64 truncate px-2 py-1.5 font-mono text-ink">
                                          {row[idx()] === null ||
                                          row[idx()] === undefined
                                            ? 'NULL'
                                            : String(row[idx()])}
                                        </td>
                                      )}
                                    </For>
                                  </tr>
                                )}
                              </For>
                            </tbody>
                          </table>
                        </div>
                      </Show>
                    </div>
                  )}
                </Show>

                <Show when={activeTab() === 'schema' && selectedTable()}>
                  {(tbl) => (
                    <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto">
                      <Card variant="outlined">
                        <Card.Header class="p-3">
                          <span class="text-xs font-medium text-ink">
                            {t('meta_heading')}
                          </span>
                        </Card.Header>
                        <Card.Body class="grid grid-cols-2 gap-2 p-3 pt-0 text-xs">
                          <span class="text-ink-muted">
                            {t('meta_filename')}
                          </span>
                          <span class="font-mono text-ink">
                            {snap().filename}
                          </span>
                          <span class="text-ink-muted">
                            {t('meta_size_bytes')}
                          </span>
                          <span class="font-mono text-ink">
                            {snap().byteSize !== null
                              ? String(snap().byteSize)
                              : '-'}
                          </span>
                          <span class="text-ink-muted">
                            {t('meta_page_size')}
                          </span>
                          <span class="font-mono text-ink">
                            {snap().pageSize !== null
                              ? String(snap().pageSize)
                              : '-'}
                          </span>
                          <span class="text-ink-muted">
                            {t('meta_encoding')}
                          </span>
                          <span class="font-mono text-ink">
                            {snap().encoding ?? '-'}
                          </span>
                          <span class="text-ink-muted">
                            {t('meta_schema_version')}
                          </span>
                          <span class="font-mono text-ink">
                            {snap().schemaVersion !== null
                              ? String(snap().schemaVersion)
                              : '-'}
                          </span>
                        </Card.Body>
                      </Card>

                      <div class="overflow-auto rounded-md border border-edge-muted">
                        <table class="w-full border-collapse text-left text-xs">
                          <thead class="border-b border-edge-divider bg-control">
                            <tr>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_name')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_type')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_nullability')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_default')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_non_null')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_nulls')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_distinct')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_min')}
                              </th>
                              <th class="px-2 py-1.5 font-medium text-ink">
                                {t('col_max')}
                              </th>
                            </tr>
                          </thead>
                          <tbody>
                            <For each={tbl().columns}>
                              {(col) => (
                                <tr class="border-b border-edge-divider last:border-b-0">
                                  <td class="px-2 py-1.5 font-mono text-ink">
                                    <span class="flex items-center gap-1">
                                      <span>{col.name}</span>
                                      <Show when={col.primaryKey}>
                                        <Badge variant="accent" size="xs">
                                          {t('badge_primary_key')}
                                        </Badge>
                                      </Show>
                                    </span>
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink-muted">
                                    {col.dataType}
                                  </td>
                                  <td class="px-2 py-1.5 text-ink-muted">
                                    {col.nullable
                                      ? t('badge_nullable')
                                      : t('badge_not_null')}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink-muted">
                                    {col.defaultValue ?? '-'}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink">
                                    {col.stats
                                      ? String(col.stats.nonNullCount)
                                      : '-'}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink">
                                    {col.stats
                                      ? String(col.stats.nullCount)
                                      : '-'}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink">
                                    {col.stats
                                      ? String(col.stats.distinctCount)
                                      : '-'}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink-muted">
                                    {col.stats?.minValue ?? '-'}
                                  </td>
                                  <td class="px-2 py-1.5 font-mono text-ink-muted">
                                    {col.stats?.maxValue ?? '-'}
                                  </td>
                                </tr>
                              )}
                            </For>
                          </tbody>
                        </table>
                      </div>
                    </div>
                  )}
                </Show>

                <Show when={activeTab() === 'query'}>
                  <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
                    <div class="min-h-24 overflow-hidden rounded-md border border-edge-muted">
                      <CodeMirror
                        text={sqlText()}
                        fileType="sql"
                        readOnly={false}
                        aria-label={t('label_sql_editor')}
                        onTextChange={(next: string) => setSqlText(next)}
                        onSave={async () => {
                          handleRunQuery();
                        }}
                      />
                    </div>
                    <div class="flex items-center justify-between gap-2">
                      <span class="text-xs text-ink-muted">
                        {t('footer_readonly_hint')}
                      </span>
                      <Button
                        type="button"
                        variant="primary"
                        size="sm"
                        data-testid="sqlite-run-query"
                        onClick={handleRunQuery}
                      >
                        {t('action_run_query')}
                      </Button>
                    </div>

                    <Show when={queryResult()?.status === 'error'}>
                      <Card
                        variant="outlined"
                        class="border-failure/40 bg-failure-bg"
                      >
                        <Card.Body
                          class="p-2.5 text-xs text-failure-ink"
                          role="alert"
                          data-testid="sqlite-query-error"
                        >
                          {t('error_readonly_rejected', {
                            reason: queryResult()?.error ?? 'unknown',
                          })}
                        </Card.Body>
                      </Card>
                    </Show>

                    <Show
                      when={queryResult() && queryResult()?.status !== 'error'}
                      fallback={
                        <Show when={!queryResult()}>
                          <p class="text-xs text-ink-muted">
                            {t('state_no_query_result')}
                          </p>
                        </Show>
                      }
                    >
                      <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
                        <div class="flex items-center gap-2 text-xs text-ink-muted">
                          <Badge variant="outline" size="xs">
                            {t('badge_rows_count', {
                              count: queryResult()?.returnedRows ?? 0,
                            })}
                          </Badge>
                          <Show when={queryResult()?.truncatedByBytes}>
                            <Badge variant="outline" size="xs">
                              {t('badge_truncated')}
                            </Badge>
                          </Show>
                        </div>
                        <div class="min-h-0 flex-1 overflow-auto rounded-md border border-edge-muted">
                          <table class="w-full border-collapse text-left text-xs">
                            <thead class="border-b border-edge-divider bg-control">
                              <tr>
                                <For each={queryResult()?.columns ?? []}>
                                  {(col) => (
                                    <th class="px-2 py-1.5 font-medium text-ink">
                                      {col}
                                    </th>
                                  )}
                                </For>
                              </tr>
                            </thead>
                            <tbody>
                              <For each={queryResult()?.rows ?? []}>
                                {(row) => (
                                  <tr class="border-b border-edge-divider last:border-b-0">
                                    <For each={queryResult()?.columns ?? []}>
                                      {(_, idx) => (
                                        <td class="max-w-64 truncate px-2 py-1.5 font-mono text-ink">
                                          {row[idx()] === null ||
                                          row[idx()] === undefined
                                            ? 'NULL'
                                            : String(row[idx()])}
                                        </td>
                                      )}
                                    </For>
                                  </tr>
                                )}
                              </For>
                            </tbody>
                          </table>
                        </div>
                      </div>
                    </Show>
                  </div>
                </Show>

                <Show when={exportPreview()}>
                  {(output) => (
                    <Card variant="outlined">
                      <Card.Header class="flex flex-row items-center justify-between gap-2 p-2">
                        <span class="text-xs font-medium text-ink">
                          {t('label_export_preview')}
                        </span>
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => {
                            void handleCopyExport();
                          }}
                        >
                          {t('action_copy_export')}
                        </Button>
                      </Card.Header>
                      <Card.Body class="max-h-36 overflow-auto p-2 pt-0">
                        <pre
                          class="whitespace-pre-wrap font-mono text-xs text-ink"
                          data-testid="sqlite-export-preview"
                        >
                          {output()}
                        </pre>
                      </Card.Body>
                    </Card>
                  )}
                </Show>
              </div>
            </div>
          )}
        </Show>
      </SplitPanel.Body>

      <SplitPanel.Footer class="flex items-center justify-between gap-2 text-xs text-ink-muted">
        <span>{t('footer_readonly_hint')}</span>
        <Show when={selectedTable()}>
          {(tbl) => <span class="font-mono">{tbl().name}</span>}
        </Show>
      </SplitPanel.Footer>
    </SplitPanel.Root>
  );
}

export function SqlitePreviewSlot(props: ComponentProps): JSX.Element {
  return <SqliteViewerPanel {...props} />;
}

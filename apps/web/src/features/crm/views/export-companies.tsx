import { formatLocale, type TranslationKey, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import type { CrmCompanyEntity } from '@entity';
import { Button, Dialog, Panel } from '@ui';
import { Skeleton } from '@ui/components/Skeleton';
import { For, Show } from 'solid-js';
import { useCrmContext } from '../context/crm-context';
import {
  COMPANY_EXPORT_COLUMNS,
  createCrmCsv,
  type ExportColumn,
  PEOPLE_EXPORT_COLUMNS,
} from '../core/export';
import type { CrmPerson } from '../core/people';
import { createCrmExport } from '../primitives/export-companies';

const COLUMN_LABELS: Record<string, TranslationKey> = {
  domains: 'crmExtra.colDomains',
  email: 'crmExtra.email',
  companyName: 'crmExtra.company',
  lastInteraction: 'crmExtra.colLastInteraction',
  firstInteraction: 'crmExtra.colFirstInteraction',
  description: 'crmExtra.colDescription',
  emailSync: 'crmExtra.colEmailSync',
  createdAt: 'crmExtra.colDateAdded',
  companyId: 'crmExtra.colCompanyId',
};

export function CrmExport(props: {
  kind: 'companies' | 'people';
  currentView: string;
  onClose: () => void;
  onLoad: (
    scope: 'current' | 'all',
    signal: AbortSignal,
    progress: (count: number) => void
  ) => Promise<{ companies?: CrmCompanyEntity[]; people?: CrmPerson[] }>;
}) {
  const { userEmail: idToEmail, downloadCsv } = useCrmContext();
  const definitions = useCrmContext().createExportDefinitions(
    () => props.kind === 'companies'
  );
  const {
    baseColumns,
    scope,
    setScope,
    selected,
    setSelected,
    rows,
    setRows,
    pending,
    progress,
    error,
    setError,
    columns,
    selectedColumns,
    metadataLoading,
    metadataError,
    filename,
    prepare,
  } = createCrmExport(props, {
    baseColumns:
      props.kind === 'people' ? PEOPLE_EXPORT_COLUMNS : COMPANY_EXPORT_COLUMNS,
    definitions,
    userEmail: idToEmail,
  });
  // The file keeps the English headers that the CSV import reads back.
  const columnLabel = (column: ExportColumn) => {
    const people = props.kind === 'people';
    if (column.id === 'name')
      return people ? t('crmExtra.colName') : t('crmExtra.company');
    if (column.id === 'id')
      return people ? t('crmExtra.colContactId') : t('crmExtra.colCompanyId');
    const key = COLUMN_LABELS[column.id];
    return key ? t(key) : column.label;
  };
  async function download() {
    const data = rows();
    if (!data || !selectedColumns().length) return;
    const { saved } = await downloadCsv(
      createCrmCsv(selectedColumns(), data),
      filename()
    );
    // Keep the dialog open when the platform save flow is canceled or fails.
    if (saved) props.onClose();
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && props.onClose()}
      class="w-[560px] max-w-[calc(100vw-2rem)]"
    >
      <Panel>
        <Panel.Body>
          <div class="flex max-h-[85vh] flex-col">
            <div class="px-5 pt-5 pb-4">
              <Dialog.Title class="text-base font-semibold">
                {props.kind === 'people'
                  ? t('crmExtra.exportTitlePeople')
                  : t('crmExtra.exportTitleCompanies')}
              </Dialog.Title>
              <Dialog.Description class="mt-1 text-sm text-ink-muted">
                {t('crmExtra.exportIntro')}
              </Dialog.Description>
            </div>
            <div class="min-h-0 overflow-auto px-5 pb-4 flex flex-col gap-5">
              <fieldset disabled={pending()} class="flex flex-col gap-2">
                <legend class="mb-2 text-xs font-medium text-ink-muted">
                  {t('crmExtra.records')}
                </legend>
                <For each={['current', 'all'] as const}>
                  {(value) => (
                    <label class="flex items-start gap-3 rounded-lg bg-hover/50 p-3 text-sm">
                      <input
                        type="radio"
                        name="crm-export-scope"
                        value={value}
                        checked={scope() === value}
                        onChange={() => {
                          setScope(value);
                          setRows(undefined);
                          setError('');
                        }}
                        class="mt-0.5 accent-accent"
                      />
                      <span>
                        <span class="block font-medium">
                          {value === 'current'
                            ? t('crmExtra.exportCurrentView', {
                                name: props.currentView,
                              })
                            : props.kind === 'people'
                              ? t('crmExtra.exportAllPeople')
                              : t('crmExtra.exportAllCompanies')}
                        </span>
                        <span class="mt-1 block text-xs text-ink-muted">
                          {value === 'current'
                            ? t('crmExtra.exportCurrentHint')
                            : t('crmExtra.exportAllHint')}
                        </span>
                      </span>
                    </label>
                  )}
                </For>
              </fieldset>
              <fieldset
                disabled={pending()}
                aria-label={t('crmExtra.exportColumns')}
              >
                <div class="mb-2 flex items-center justify-between gap-3">
                  <span class="text-xs font-medium text-ink-muted">
                    {t('crmExtra.columnsSelected', {
                      count: selectedColumns().length,
                    })}
                  </span>
                  <div class="flex gap-2 text-xs">
                    <button
                      type="button"
                      class="text-ink-muted hover:text-ink"
                      onClick={() =>
                        setSelected(columns().map((column) => column.id))
                      }
                    >
                      {t('crmExtra.selectAll')}
                    </button>
                    <span class="text-ink-extra-muted">/</span>
                    <button
                      type="button"
                      class="text-ink-muted hover:text-ink"
                      onClick={() => setSelected([])}
                    >
                      {t('crmExtra.clear')}
                    </button>
                  </div>
                </div>
                <div class="grid grid-cols-2 gap-x-3 gap-y-1">
                  <For each={baseColumns}>
                    {(column) => (
                      <label class="flex min-w-0 items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-hover">
                        <input
                          type="checkbox"
                          class="accent-accent"
                          checked={selected().includes(column.id)}
                          onChange={(event) =>
                            setSelected((current) =>
                              event.currentTarget.checked
                                ? [...current, column.id]
                                : current.filter((id) => id !== column.id)
                            )
                          }
                        />
                        <span class="truncate" title={columnLabel(column)}>
                          {columnLabel(column)}
                        </span>
                      </label>
                    )}
                  </For>
                </div>
                <Show when={columns().length > baseColumns.length}>
                  <details class="mt-3 rounded-lg bg-hover/40 px-3 py-2">
                    <summary class="text-xs font-medium text-ink-muted">
                      {t('crmExtra.additionalProperties', {
                        count: columns().length - baseColumns.length,
                      })}
                    </summary>
                    <div class="mt-2 grid grid-cols-2 gap-x-3 gap-y-1">
                      <For each={columns().slice(baseColumns.length)}>
                        {(column) => (
                          <label class="flex min-w-0 items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-hover">
                            <input
                              type="checkbox"
                              class="accent-accent"
                              checked={selected().includes(column.id)}
                              onChange={(event) =>
                                setSelected((current) =>
                                  event.currentTarget.checked
                                    ? [...current, column.id]
                                    : current.filter((id) => id !== column.id)
                                )
                              }
                            />
                            <span class="truncate" title={column.label}>
                              {column.label}
                            </span>
                          </label>
                        )}
                      </For>
                    </div>
                  </details>
                </Show>
                <Show when={metadataLoading()}>
                  <Skeleton.Root
                    label={t('crmExtra.loadingPropertyColumns')}
                    class="mt-2 flex flex-col"
                  >
                    <For each={[120, 96, 140]}>
                      {(width) => (
                        <span class="flex h-7 items-center gap-2">
                          <Skeleton.Box radius="sm" class="size-4" />
                          <Skeleton.Line size="sm" width={width} />
                        </span>
                      )}
                    </For>
                  </Skeleton.Root>
                </Show>
                <Show when={metadataError()}>
                  <p role="alert" class="mt-2 text-sm text-failure">
                    {t('crmExtra.propertiesFailed')}
                  </p>
                </Show>
              </fieldset>
              <Show when={rows()}>
                {(data) => (
                  <div class="flex flex-col gap-2">
                    <p role="status" class="text-sm font-medium">
                      {t('crmExtra.exportCounts', {
                        records: data().length.toLocaleString(formatLocale()),
                        columns: selectedColumns().length,
                      })}
                    </p>
                    <Show
                      when={data().length}
                      fallback={
                        <p class="text-xs text-ink-muted">
                          {t('crmExtra.noRecordsMatch')}
                        </p>
                      }
                    >
                      <div class="overflow-x-auto rounded-lg bg-hover/40 p-2">
                        <table
                          class="w-full text-left text-xs"
                          aria-label={t('crmExtra.exportPreview')}
                        >
                          <thead>
                            <tr>
                              <For each={selectedColumns()}>
                                {(column) => (
                                  <th class="whitespace-nowrap px-2 py-2 font-medium text-ink-muted">
                                    {column.label}
                                  </th>
                                )}
                              </For>
                            </tr>
                          </thead>
                          <tbody>
                            <For each={data().slice(0, 3)}>
                              {(record) => (
                                <tr>
                                  <For each={selectedColumns()}>
                                    {(column) => (
                                      <td
                                        class="max-w-40 truncate px-2 py-1.5"
                                        title={String(record[column.id] ?? '')}
                                      >
                                        {String(record[column.id] ?? '')}
                                      </td>
                                    )}
                                  </For>
                                </tr>
                              )}
                            </For>
                          </tbody>
                        </table>
                      </div>
                      <p class="text-xs text-ink-muted">
                        {t('crmExtra.previewRows', {
                          count: Math.min(3, data().length),
                        })}
                      </p>
                    </Show>
                  </div>
                )}
              </Show>
              <Show when={pending()}>
                <p role="status" class="text-sm text-ink-muted">
                  {t('crmExtra.preparingRecords')}{' '}
                  {progress()
                    ? t('crmExtra.loadedCount', {
                        count: progress().toLocaleString(formatLocale()),
                      })
                    : ''}
                </p>
              </Show>
              <Show when={error()}>
                <p role="alert" class="text-sm text-failure">
                  {error()}
                </p>
              </Show>
            </div>
            <div class="flex items-center gap-3 border-t border-edge-muted px-5 py-4">
              <span
                class="mr-auto min-w-0 truncate text-xs text-ink-muted"
                title={filename()}
              >
                {filename()}
              </span>
              <Button variant="ghost" onClick={props.onClose}>
                {t('crmExtra.cancel')}
              </Button>
              <Button
                variant="secondary"
                disabled={
                  pending() ||
                  !selectedColumns().length ||
                  metadataLoading() ||
                  metadataError()
                }
                onClick={() =>
                  fireAndForget(rows() ? download() : prepare(), 'crm')
                }
              >
                {pending()
                  ? t('crmExtra.preparing')
                  : rows()
                    ? t('crmExtra.downloadCsv')
                    : t('crmExtra.prepareExport')}
              </Button>
            </div>
          </div>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}

import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Dialog, Panel } from '@ui';
import { Show } from 'solid-js';
import { PipelineImportFailures } from '../components/pipeline-import-failures';
import { useCrmContext } from '../context/crm-context';
import type { PipelineTransfer } from '../context/pipelines';
import type { TrackedPipeline } from '../core/pipeline';
import { pipelineRecordHeaders } from '../core/pipeline-csv';
import { createPipelineImport } from '../primitives/pipeline-transfer';

export function PipelineImport(props: {
  pipeline: TrackedPipeline;
  transfer: PipelineTransfer;
  onClose: () => void;
}) {
  const { plan, error, reading, pending, resolved, result, read, run } =
    createPipelineImport(
      props.pipeline,
      props.transfer,
      useCrmContext().phoneNumbers
    );
  const [name, key] = pipelineRecordHeaders(props.pipeline.recordType);

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !pending() && props.onClose()}
      class="w-112 max-w-[calc(100vw-2rem)]"
    >
      <Panel>
        <Panel.Body>
          <div class="flex flex-col gap-4 p-5">
            <Dialog.Title class="text-base font-semibold">
              {t('crmExtra.importInto', { name: props.pipeline.name })}
            </Dialog.Title>
            <Dialog.Description class="text-sm text-ink-muted">
              {props.pipeline.recordType === 'company'
                ? t('crmExtra.importIntoCompanies', { key, name })
                : t('crmExtra.importIntoContacts', { key, name })}
            </Dialog.Description>
            <input
              aria-label={t('crmExtra.pipelineCsv')}
              type="file"
              accept=".csv,text/csv"
              disabled={reading() || pending()}
              onChange={(e) =>
                fireAndForget(read(e.currentTarget.files?.[0]), 'crm')
              }
              class="text-sm"
            />
            <Show when={plan()}>
              {(current) => (
                <div class="flex flex-col gap-1 text-sm">
                  <p>
                    {t('crmExtra.importReady', {
                      count: current().rows.length.toLocaleString(
                        formatLocale()
                      ),
                    })}
                  </p>
                  <Show when={current().columns.length}>
                    <p class="text-ink-muted">
                      {t('crmExtra.importFills', {
                        columns: current().columns.join(', '),
                      })}
                    </p>
                  </Show>
                  <Show when={current().ignored.length}>
                    <p class="text-ink-muted">
                      {t('crmExtra.importIgnored', {
                        columns: current().ignored.join(', '),
                      })}
                    </p>
                  </Show>
                  <Show when={current().skipped}>
                    <p class="text-ink-muted">
                      {t('crmExtra.importSkippedRows', {
                        count: current().skipped.toLocaleString(formatLocale()),
                        key,
                      })}
                    </p>
                  </Show>
                  <Show when={current().invalidCells}>
                    <p class="text-ink-muted">
                      {t('crmExtra.importInvalidCells', {
                        count: current().invalidCells.toLocaleString(
                          formatLocale()
                        ),
                      })}
                    </p>
                  </Show>
                  <Show when={current().invalidSystemRows}>
                    <p class="text-ink-muted">
                      {t('crmExtra.importInvalidRows', {
                        count: current().invalidSystemRows.toLocaleString(
                          formatLocale()
                        ),
                      })}
                    </p>
                  </Show>
                </div>
              )}
            </Show>
            <Show when={result()}>
              {(done) => (
                <p role="status" class="text-sm">
                  {t('crmExtra.importAdded', {
                    count: done().added.toLocaleString(formatLocale()),
                  })}
                  <Show when={done().present}>
                    {' '}
                    {t('crmExtra.importPresent', {
                      count: done().present.toLocaleString(formatLocale()),
                    })}
                  </Show>
                  <Show when={done().unresolved}>
                    {' '}
                    {t('crmExtra.importUnresolved', {
                      count: done().unresolved.toLocaleString(formatLocale()),
                    })}
                  </Show>
                </p>
              )}
            </Show>
            <PipelineImportFailures
              addLabel={
                props.pipeline.recordType === 'company'
                  ? t('crmExtra.addDeal')
                  : t('crmExtra.addContact')
              }
              failures={result()?.invalid}
            />
            <Show when={error()}>
              <p role="alert" class="text-sm text-failure">
                {error()}
              </p>
            </Show>
            <div class="flex justify-end gap-2">
              <Button
                variant="ghost"
                disabled={pending()}
                onClick={props.onClose}
              >
                {t('crmExtra.close')}
              </Button>
              <Button
                variant="secondary"
                disabled={reading() || pending() || !plan()}
                onClick={() => fireAndForget(run(), 'crm')}
              >
                {pending()
                  ? t('crmExtra.importMatched', {
                      count: resolved().toLocaleString(formatLocale()),
                    })
                  : reading()
                    ? t('crmExtra.reading')
                    : t('crmExtra.import')}
              </Button>
            </div>
          </div>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}

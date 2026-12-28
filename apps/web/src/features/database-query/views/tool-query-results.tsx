import { t } from '@app/lib/i18n';
import {
  DATABASE_QUERY_CHART_MODES,
  type DatabaseQueryDisplayMode,
} from '@rox-one/lexical-core/nodes/databaseQueryData';
import { OptionSelect } from '@ui/components/OptionSelect';
import { createMemo, createSignal, Show } from 'solid-js';
import { match, P } from 'ts-pattern';
import { QueryResults } from '../components/query-results';
import { useAnswerDisplay } from '../context/answer-display';
import type { QueryAnswer } from '../core/query';
import { availableDisplayModes, chartModeLabel } from '../core/query-chart';

type DisplayOption = { value: DatabaseQueryDisplayMode; label: string };

/** A shared result surface for native chat and MCP database tools. */
export function ToolQueryResults(props: {
  answer: QueryAnswer;
  sql: string;
  preferredDisplay?: DatabaseQueryDisplayMode;
  showSql: boolean;
}) {
  const display = useAnswerDisplay();
  const names = display.names(() => props.answer);
  const [chosenDisplay, setDisplay] = createSignal<DatabaseQueryDisplayMode>();
  const rowCount = () => props.answer.rows.length;
  const modes = createMemo(() =>
    availableDisplayModes(props.answer).map(
      (value): DisplayOption => ({
        value,
        label: match(value)
          .with('scalar', () => t('databaseAnswers.answer'))
          .with('table', () => t('databaseAnswers.table'))
          .with(P.union(...DATABASE_QUERY_CHART_MODES), chartModeLabel)
          .exhaustive(),
      })
    )
  );
  const current = () =>
    modes().find(
      (mode) => mode.value === (chosenDisplay() ?? props.preferredDisplay)
    ) ?? modes()[0];
  return (
    <div class="min-w-0 space-y-3 p-3">
      <div class="flex items-center justify-between gap-3">
        <OptionSelect
          label={t('databaseAnswers.displayResults')}
          size="sm"
          options={modes()}
          value={current().value}
          onChange={setDisplay}
        />
        <span class="text-xs text-ink-muted">
          {t('databaseAnswers.rowCount', { count: rowCount() })}
        </span>
      </div>
      <QueryResults
        answer={props.answer}
        displayMode={current().value}
        names={names()}
        display={display}
        compact
      />
      <Show when={props.showSql}>
        <details class="text-xs text-ink-muted">
          <summary>{t('databaseAnswers.viewSql')}</summary>
          <pre class="mt-2 max-h-40 overflow-auto whitespace-pre-wrap rounded bg-hover p-2">
            {props.sql}
          </pre>
        </details>
      </Show>
    </div>
  );
}

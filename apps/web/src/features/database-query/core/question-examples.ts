import { t } from '@app/lib/i18n';
import type { QuerySchema } from './query';

/** Examples use actual selected column names; Automatic can discover any source. */
export function questionExamples(schema: QuerySchema): string[] {
  if (!schema.databaseId)
    return [
      t('databaseAnswers.exampleCustomers'),
      t('databaseAnswers.exampleTickets'),
      t('databaseAnswers.exampleRevenue'),
    ];
  const table =
    schema.tables.find((entry) => entry.id === schema.focusTableId) ??
    schema.tables.find((entry) => !entry.platform);
  if (!table) return [t('databaseAnswers.askPlaceholder')];
  const examples = [
    t('databaseAnswers.exampleCount', { table: table.name }),
    t('databaseAnswers.exampleShow', { table: table.name }),
  ];
  const category = table.columns.find((column) => column.options.length > 0);
  const date = table.columns.find(
    (column) => column.type.toLowerCase() === 'date'
  );
  if (category)
    examples.push(
      t('databaseAnswers.exampleChart', {
        table: table.name,
        column: category.name,
      })
    );
  if (date)
    examples.push(
      t('databaseAnswers.exampleOrdered', {
        table: table.name,
        column: date.name,
      })
    );
  return examples;
}

import { setInterfaceLanguage } from '@app/lib/i18n';
import { showDatabaseSql } from '@core/constant/featureFlags';
import { fireEvent, render, screen } from '@solidjs/testing-library';
import { okAsync } from 'neverthrow';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { QueryDatabasePicker } from '../components/query-database-picker';
import type { QueryAnswer } from '../core/query';
import { availableDisplayModes, chartModeLabel } from '../core/query-chart';
import { PlainAnswerDisplay } from '../tests/plain-answer-display';
import { QueryEditor } from './query-editor';
import { ToolQueryResults } from './tool-query-results';

const answer: QueryAnswer = {
  columns: [
    { name: 'Команда', kind: 'text' },
    { name: 'Заявки', kind: 'number' },
  ],
  rows: [
    [
      { type: 'text', value: 'Поддержка' },
      { type: 'number', value: 12 },
    ],
    [
      { type: 'text', value: 'Продажи' },
      { type: 'number', value: 4 },
    ],
  ],
  rowIds: [],
  readTables: [],
  readDatabaseIds: [],
  truncatedTables: [],
};

/** Words the Russian interface keeps in Latin letters. */
const KEPT = /\b(?:SQL|SELECT|Ctrl|Enter)\b/g;

/** Every English word a person reads or hears, the SQL editor's own text aside. */
function englishWords(root: Element): string[] {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const seen: string[] = [];
  while (walker.nextNode()) {
    const parent = walker.currentNode.parentElement;
    if (!parent?.closest('.cm-editor, pre, style'))
      seen.push(walker.currentNode.textContent ?? '');
  }
  for (const element of root.querySelectorAll('*'))
    for (const name of ['aria-label', 'title', 'placeholder'])
      if (!element.closest('.cm-editor, svg svg'))
        seen.push(element.getAttribute(name) ?? '');
  return seen
    .map((text) => text.replace(KEPT, '').trim())
    .filter((text) => /[A-Za-z]{2,}/.test(text));
}

describe('database questions in Russian', () => {
  beforeEach(() => {
    setInterfaceLanguage('ru');
    showDatabaseSql.enabled = true;
  });
  afterEach(() => {
    setInterfaceLanguage('en');
    showDatabaseSql.enabled = false;
  });

  it('words the editor, its answer and its SQL panel in Russian', async () => {
    const rendered = render(() => (
      <PlainAnswerDisplay>
        <QueryEditor
          initial={{ sql: 'SELECT 1', prompt: '', displayMode: 'table' }}
          schema={{ name: 'Работа', databaseId: 'db', tables: [] }}
          capabilities={{ generate: vi.fn(), read: () => okAsync(answer) }}
          onSave={vi.fn()}
        />
      </PlainAnswerDisplay>
    ));
    await rendered.findByRole('button', { name: 'Вставить' });
    expect(englishWords(rendered.container)).toEqual([]);

    fireEvent.click(rendered.getByRole('button', { name: 'SQL' }));
    fireEvent.input(
      rendered.getByRole('textbox', { name: 'Вопрос к вашей базе данных' }),
      { target: { value: 'Сколько заявок?' } }
    );
    await rendered.findByText('Вопрос изменён · обновите ответ');
    expect(englishWords(rendered.container)).toEqual([]);
    rendered.unmount();
  });

  it('words the database picker in Russian', async () => {
    const rendered = render(() => (
      <QueryDatabasePicker
        databases={[{ id: 'db', name: 'Работа' }]}
        onChange={vi.fn()}
      />
    ));
    fireEvent.click(
      rendered.getByRole('button', { name: 'База данных: Автоматически' })
    );
    await screen.findByText('Выбирает ИИ');
    expect(englishWords(document.body)).toEqual([]);
    rendered.unmount();
  });

  it('words an answer in the chat in Russian and counts its rows', () => {
    const rendered = render(() => (
      <PlainAnswerDisplay>
        <ToolQueryResults
          showSql
          answer={answer}
          sql="SELECT team FROM tickets"
          preferredDisplay="table"
        />
      </PlainAnswerDisplay>
    ));
    expect(rendered.getByText('2 строки')).toBeTruthy();
    expect(availableDisplayModes(answer)).toContain('bar');
    expect(chartModeLabel('bar')).toBe('Столбчатая диаграмма');
    expect(englishWords(rendered.container)).toEqual([]);
    rendered.unmount();
  });
});

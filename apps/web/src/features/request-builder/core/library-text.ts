// Kept apart from the card catalog, which loads only when it is needed.
export const HEADINGS = {
  prompt: 'Задача',
  rule: 'Правило',
  checklist: 'Самопроверка',
  workflow: 'Порядок работы',
  metric: 'Критерий оценки',
};

export const SCOPE =
  'Приоритет у исходной задачи и требуемого формата ответа. Применяй только уместные шаги, не расширяй полномочия. При нехватке данных укажи пробелы. Не добавляй оценку в ответ с фиксированной схемой.';

// A stored offset is valid only for the unchanged appended suffix. Manual
// edits clear it in the shared draft, including edits from another composer.
export function beforeLibrary(instructions: string, offset?: number) {
  if (offset === undefined || offset < 0 || offset >= instructions.length)
    return;
  const tail = instructions.slice(offset);
  const gap = offset ? '\n\n' : '';
  // The scope is left out of an addition when the kept text already has it.
  const starts = [
    SCOPE + '\n\n',
    ...Object.values(HEADINGS).map((heading) => heading + '\n'),
  ];
  if (!starts.some((start) => tail.startsWith(gap + start))) return;
  return instructions.slice(0, offset);
}

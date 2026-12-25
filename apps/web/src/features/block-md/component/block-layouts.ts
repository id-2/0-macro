import type { BlockViewConfig, BlockViewRow } from './block-views';

const DAY = 86_400_000;

/** Days since 1970-01-01 of a UTC calendar date; `month` is 0-based and
 * may overflow into the next or previous year. Years below 100 stay as
 * given, unlike `Date.UTC`. */
export function utcDay(year: number, month: number, date: number) {
  const time = new Date(0).setUTCFullYear(year, month, date);
  return time / DAY;
}

/** Days since 1970-01-01 for a `YYYY-MM-DD` value, or undefined. */
export function dayNumber(value: string | undefined) {
  if (!value || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return;
  const day = utcDay(
    Number(value.slice(0, 4)),
    Number(value.slice(5, 7)) - 1,
    Number(value.slice(8, 10))
  );
  return Number.isFinite(day) && dayValue(day) === value ? day : undefined;
}

export function dayValue(day: number) {
  return new Date(day * DAY).toISOString().slice(0, 10);
}

/** The properties any row stores with the type, in first-seen order. */
export function fieldsOfType(
  rows: readonly BlockViewRow[],
  wanted: 'date' | 'number' | 'location'
) {
  const names = new Set<string>();
  for (const row of rows) {
    for (const [name, type] of Object.entries(row.fieldTypes ?? {}))
      if (type === wanted) names.add(name);
  }
  return [...names];
}

/** The row's date in a property it stores as a date. A text property of the
 * same name on another block does not count, so moving a block never
 * rewrites text. */
export function dateOf(row: BlockViewRow, field: string) {
  return row.fieldTypes?.[field] === 'date'
    ? dayNumber(row.fields[field])
    : undefined;
}

/** The date property a calendar or timeline uses: the saved one, else the
 * first date property the rows have. */
export function viewDateField(
  config: Pick<BlockViewConfig, 'date'>,
  fields: readonly string[]
) {
  return config.date || fields[0] || '';
}

export type CalendarDay = {
  day: number;
  value: string;
  inMonth: boolean;
  rows: BlockViewRow[];
};

/**
 * The weeks of a month, Monday first, each day with the rows dated on it in
 * their projected order. `month` is 0-based.
 */
export function calendarMonth(
  rows: readonly BlockViewRow[],
  field: string,
  year: number,
  month: number
) {
  const first = utcDay(year, month, 1);
  const last = utcDay(year, month + 1, 0);
  // 1970-01-01 was a Thursday; shift so Monday is 0.
  const weekday = (day: number) => (((day + 3) % 7) + 7) % 7;
  const start = first - weekday(first);
  const end = last + 6 - weekday(last);
  const byDay = new Map<number, BlockViewRow[]>();
  let undated = 0;
  for (const row of rows) {
    const day = dateOf(row, field);
    if (day === undefined) {
      undated++;
      continue;
    }
    if (day < start || day > end) continue;
    const existing = byDay.get(day);
    if (existing) existing.push(row);
    else byDay.set(day, [row]);
  }
  const days: CalendarDay[] = [];
  for (let day = start; day <= end; day++) {
    days.push({
      day,
      value: dayValue(day),
      inMonth: day >= first && day <= last,
      rows: byDay.get(day) ?? [],
    });
  }
  return { days, undated };
}

export type TimelineBar = {
  row: BlockViewRow;
  start: number;
  end: number;
  /** Offset and length as fractions of the whole range. */
  left: number;
  width: number;
};

/**
 * Bars for every row with a start date, ordered by start. A row without an
 * end, or whose end precedes its start, lasts one day.
 */
export function timelineBars(
  rows: readonly BlockViewRow[],
  field: string,
  endField?: string
) {
  const dated: Omit<TimelineBar, 'left' | 'width'>[] = [];
  let undated = 0;
  let from = Infinity;
  let to = -Infinity;
  for (const row of rows) {
    const start = dateOf(row, field);
    if (start === undefined) {
      undated++;
      continue;
    }
    const finish = endField ? dateOf(row, endField) : undefined;
    const end = finish !== undefined && finish >= start ? finish : start;
    dated.push({ row, start, end });
    from = Math.min(from, start);
    to = Math.max(to, end);
  }
  // Keep the projected order between bars that start on the same day.
  const order = new Map(dated.map((bar, index) => [bar, index]));
  dated.sort(
    (a, b) => a.start - b.start || (order.get(a) ?? 0) - (order.get(b) ?? 0)
  );
  const days = dated.length ? to - from + 1 : 0;
  const bars: TimelineBar[] = dated.map((bar) => ({
    ...bar,
    left: (bar.start - from) / days,
    width: (bar.end - bar.start + 1) / days,
  }));
  return { bars, from, to, days, undated };
}

export type OutlineNode = { row: BlockViewRow; children: OutlineNode[] };

/**
 * The rows as a tree by depth, in source order. A row deeper than the one
 * before it belongs to the nearest shallower row above it. The tree is built
 * from every row; a hidden row's visible descendants take its place under
 * its parent, so filtering never moves a block under another section.
 */
export function outlineTree(
  rows: readonly BlockViewRow[],
  visible?: ReadonlySet<string>
) {
  const roots: OutlineNode[] = [];
  const path: OutlineNode[] = [];
  for (const row of rows) {
    const node: OutlineNode = { row, children: [] };
    while (path.length && (path.at(-1)?.row.depth ?? 0) >= row.depth)
      path.pop();
    (path.at(-1)?.children ?? roots).push(node);
    path.push(node);
  }
  if (!visible) return roots;
  const prune = (nodes: OutlineNode[]): OutlineNode[] =>
    nodes.flatMap((node) => {
      const children = prune(node.children);
      return visible.has(node.row.key)
        ? [{ row: node.row, children }]
        : children;
    });
  return prune(roots);
}

/**
 * One lane per shallowest row, holding the rows below it until the next.
 * Sections come from every row; a lane shows its heading whenever any of
 * its visible blocks do.
 */
export function outlineLanes(
  rows: readonly BlockViewRow[],
  visible?: ReadonlySet<string>
) {
  let top = Infinity;
  for (const row of rows) top = Math.min(top, row.depth);
  const lanes: { head: BlockViewRow; rows: BlockViewRow[] }[] = [];
  for (const row of rows) {
    const lane = lanes.at(-1);
    if (row.depth === top || !lane) lanes.push({ head: row, rows: [] });
    else lane.rows.push(row);
  }
  if (!visible) return { lanes, top };
  return {
    lanes: lanes.flatMap((lane) => {
      const shown = lane.rows.filter((row) => visible.has(row.key));
      return visible.has(lane.head.key) || shown.length
        ? [{ head: lane.head, rows: shown }]
        : [];
    }),
    top,
  };
}

/** The property a kanban moves cards between, when its columns are a
 * property's values rather than tags or calculations. */
export function kanbanField(group: string) {
  return group.startsWith('field:') ? group.slice(6) : undefined;
}

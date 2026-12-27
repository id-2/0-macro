import {
  $writeRecords,
  readRecords,
} from '@core/component/LexicalMarkdown/collaboration/workspace-state';
import {
  $getNodeByKey,
  $getRoot,
  $getState,
  $setState,
  createState,
  HISTORY_PUSH_TAG,
  type LexicalEditor,
  SKIP_DOM_SELECTION_TAG,
  SKIP_SCROLL_INTO_VIEW_TAG,
} from 'lexical';
import { z } from 'zod';
import { $applyNote, type NoteChange } from './block-notes';
import { $isOutlineTarget, type OutlineBlock } from './block-outline';
import { parsePlace } from './block-places';
import { $changeReference, type ReferenceChange } from './block-references';
import { parseRollup, validRelation } from './block-rollups';
import { rulesSchema } from './block-rules';
import {
  BLOCK_LAYOUTS,
  type BlockViewRow,
  type CardPosition,
} from './block-views';
import { $changeBoardElements, type BoardChange } from './board-elements';

export const MAX_BLOCK_FIELDS = 64;
export const MAX_BLOCK_TAGS = 32;
export const MAX_SAVED_VIEWS = 64;
export const MAX_TAG_TEMPLATES = 128;

const name = z.string().trim().min(1).max(80);
const column = z.strictObject({
  name,
  type: z.enum([
    'text',
    'number',
    'date',
    'checkbox',
    'location',
    'relation',
    'rollup',
  ]),
});
const field = column.extend({ value: z.string().max(2048) });
// Concurrent additions can exceed authoring limits without invalidating
// the existing records. Enforce aggregate limits when writing, not reading.
const metadata = z.strictObject({
  tags: z.array(name),
  fields: z.array(field),
});
const saved = z.strictObject({
  name,
  config: z.strictObject({
    layout: z.enum(BLOCK_LAYOUTS),
    scope: z.literal('workspace').optional(),
    query: z.string().max(1024),
    tag: z.string().max(80),
    group: z.string().max(96),
    sort: z.string().max(96),
    descending: z.boolean(),
    rules: rulesSchema.optional(),
    date: z.string().max(80).optional(),
    end: z.string().max(80).optional(),
    columns: z.string().max(96).optional(),
    measure: z.string().max(80).optional(),
    place: z.string().max(80).optional(),
  }),
});
// A view a newer version saved, such as one with a layout this version does
// not have. It is not shown, and is written back unchanged.
const laterShape = z.looseObject({
  name,
  config: z.looseObject({ layout: z.string() }),
});
// Keep the record exactly as stored: a reparsed copy orders its keys
// differently, and writing it would overwrite a concurrent change.
const later = z.custom<z.infer<typeof laterShape>>(
  (value) => laterShape.safeParse(value).success
);
// Independent additions can cross the authoring limit after synchronization.
// Keep the merged set readable and allow it to shrink back below the limit.
const workspace = z.strictObject({
  views: z.array(saved),
  later: z.array(later).optional(),
  // A template may extend another tag's: blocks with the tag get the parent's
  // columns first, then their own. Templates saved before this have no
  // parent and read as they did.
  templates: z.array(
    z.strictObject({
      tag: name,
      extends: name.optional(),
      columns: z.array(column).max(MAX_BLOCK_FIELDS),
    })
  ),
});
const coordinate = z.number().int().min(0).max(1_000_000);
const position = z.strictObject({ x: coordinate, y: coordinate });
export type BlockData = z.infer<typeof metadata>;
export type Field = z.infer<typeof field>;
export type Workspace = z.infer<typeof workspace>;
export type SavedView = z.infer<typeof saved>;

function parseJson<T>(raw: unknown, schema: z.ZodType<T>): T | undefined {
  if (typeof raw !== 'string') return;
  try {
    return schema.safeParse(JSON.parse(raw)).data;
  } catch {
    return;
  }
}

const location = createState('blockPosition', {
  parse: (value) => (typeof value === 'string' ? value : ''),
});

export function $readWorkspace(): Workspace | undefined {
  const bag = $getRoot().exportJSON().$ ?? {};
  const records = readRecords(bag, 'blockView');
  const known = records?.filter((view) => saved.safeParse(view).success);
  const newer = records?.filter((view) => !saved.safeParse(view).success);
  return workspace.safeParse({
    views: known,
    ...(newer?.length ? { later: newer } : {}),
    templates: readRecords(bag, 'blockTemplate'),
  }).data;
}

export function $readProperties(row: OutlineBlock): BlockData | undefined {
  const node = $getNodeByKey(row.key);
  if (!node || !$isOutlineTarget(row)) return;
  const bag = node.exportJSON().$ ?? {};
  return metadata.safeParse({
    tags: readRecords(bag, 'blockTag'),
    fields: readRecords(bag, 'blockField'),
  }).data;
}

export function $projectRow(row: OutlineBlock): BlockViewRow {
  const node = $getNodeByKey(row.key);
  const data = $readProperties(row);
  return {
    ...row,
    tags: data?.tags ?? [],
    fieldTypes: Object.fromEntries(
      data?.fields.map((f) => [f.name, f.type]) ?? []
    ),
    fields: Object.fromEntries(
      data?.fields.map((f) => [f.name, f.value]) ?? []
    ),
    position: node ? parseJson($getState(node, location), position) : undefined,
  };
}

export function splitTags(value: string) {
  return [
    ...new Set(
      value
        .split(/[,，\n]/)
        .map((v) => v.trim().replace(/^#+/, '').trim())
        .filter(Boolean)
    ),
  ];
}

/** The tag's template chain, from its furthest ancestor to the tag itself.
 * A cycle, which concurrent edits can create, ends the chain where it
 * repeats. */
function templateChain(templates: Workspace['templates'], tag: string) {
  const chain: Workspace['templates'] = [];
  const seen = new Set<string>();
  let next: string | undefined = tag;
  while (next !== undefined && !seen.has(next)) {
    seen.add(next);
    const current: string = next;
    const template: Workspace['templates'][number] | undefined = templates.find(
      (t) => t.tag === current
    );
    if (!template) break;
    chain.unshift(template);
    next = template.extends;
  }
  return chain;
}

/** The columns a tag gives a block: its ancestors' first, then its own; a
 * nearer template's column of the same name wins. */
export function templateColumns(
  templates: Workspace['templates'],
  tag: string
) {
  const columns = new Map<
    string,
    Workspace['templates'][number]['columns'][number]
  >();
  for (const template of templateChain(templates, tag)) {
    for (const col of template.columns) {
      columns.delete(col.name);
      columns.set(col.name, col);
    }
  }
  return [...columns.values()];
}

/** The tags a tag extends, nearest first. */
export function templateAncestors(
  templates: Workspace['templates'],
  tag: string
) {
  return templateChain(templates, tag)
    .slice(0, -1)
    .reverse()
    .map((t) => t.tag);
}

export function withTemplates(
  data: BlockData,
  templates: Workspace['templates']
) {
  const fields = new Map(data.fields.map((f) => [f.name, f]));
  const added: Field[] = [];
  for (const tag of data.tags) {
    for (const col of templateColumns(templates, tag)) {
      if (fields.has(col.name)) continue;
      const item = { ...col, value: '' };
      fields.set(item.name, item);
      added.push(item);
    }
  }
  return { ...data, fields: [...data.fields, ...added] };
}

export function validFieldValue(f: Field) {
  if (f.value === '') return true;
  if (f.type === 'checkbox') return f.value === 'true' || f.value === 'false';
  if (f.type === 'number')
    return (
      /^[-+]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(f.value) &&
      Number.isFinite(Number(f.value))
    );
  if (f.type === 'location') return !!parsePlace(f.value);
  if (f.type === 'relation') return validRelation(f.value);
  if (f.type === 'rollup') return !!parseRollup(f.value);
  if (f.type !== 'date') return true;
  if (!/^\d{4}-\d{2}-\d{2}$/.test(f.value)) return false;
  const d = new Date(f.value);
  return (
    Number.isFinite(d.valueOf()) && d.toISOString().slice(0, 10) === f.value
  );
}

export function validateBlockData(data: BlockData, existing?: BlockData) {
  const parsed = metadata.safeParse(data).data;
  if (
    !parsed ||
    parsed.fields.length >
      Math.max(MAX_BLOCK_FIELDS, existing?.fields.length ?? 0) ||
    parsed.tags.length > Math.max(MAX_BLOCK_TAGS, existing?.tags.length ?? 0) ||
    !parsed.fields.every(validFieldValue)
  )
    return;
  const unique = new Set(parsed.fields.map((f) => f.name));
  if (
    unique.size !== parsed.fields.length ||
    new Set(parsed.tags).size !== parsed.tags.length
  )
    return;
  return parsed;
}

/** Whether a template extends itself, directly or through its ancestors. */
function extendsItself(
  templates: Workspace['templates'],
  template: Workspace['templates'][number]
) {
  return (
    template.extends !== undefined &&
    (template.extends === template.tag ||
      templateAncestors(templates, template.extends).includes(template.tag))
  );
}

/**
 * The workspace when it is valid. A template may not start extending a tag
 * that leads back to it; a loop that concurrent edits already merged into
 * `current` does not block other writes, and is repaired by changing a
 * template's parent.
 */
export function validateWorkspace(value: Workspace, current?: Workspace) {
  const parsed = workspace.safeParse(value).data;
  const names = [...(parsed?.views ?? []), ...(parsed?.later ?? [])].map(
    (view) => view.name
  );
  if (
    !parsed ||
    new Set(names).size !== names.length ||
    new Set(parsed.templates.map((template) => template.tag)).size !==
      parsed.templates.length ||
    parsed.templates.some(
      (template) =>
        new Set(template.columns.map((column) => column.name)).size !==
          template.columns.length ||
        (extendsItself(parsed.templates, template) &&
          current?.templates.find((t) => t.tag === template.tag)?.extends !==
            template.extends)
    )
  )
    return;
  return parsed;
}

type Change =
  | { kind: 'note'; change: NoteChange }
  | ReferenceChange
  | { kind: 'workspace'; before: Workspace; value: Workspace }
  | {
      kind: 'properties';
      row: OutlineBlock;
      before: BlockData;
      value: BlockData;
      template?: Workspace;
      /** The tag the saved template extends, if any. */
      extends?: string;
    }
  | { kind: 'move'; row: BlockViewRow; value: CardPosition }
  | BoardChange;

function $changeWorkspace(before: Workspace, value: Workspace) {
  const current = $readWorkspace();
  const checked = validateWorkspace(value, current);
  if (
    !current ||
    !checked ||
    checked.views.length + (checked.later?.length ?? 0) >
      Math.max(
        MAX_SAVED_VIEWS,
        current.views.length + (current.later?.length ?? 0)
      ) ||
    checked.templates.length >
      Math.max(MAX_TAG_TEMPLATES, current.templates.length) ||
    JSON.stringify(before) !== JSON.stringify(current)
  )
    return false;
  $writeRecords(
    $getRoot(),
    'blockView',
    [...checked.views, ...(checked.later ?? [])],
    (v) => v.name
  );
  $writeRecords($getRoot(), 'blockTemplate', checked.templates, (t) => t.tag);
  return true;
}

function $changeProperties(change: Extract<Change, { kind: 'properties' }>) {
  const { row, before, value, template } = change;
  const node = $getNodeByKey(row.key);
  const current = $readProperties(row);
  const parsed = current && validateBlockData(value, current);
  if (!node || !parsed || JSON.stringify(before) !== JSON.stringify(current))
    return false;
  if (template) {
    const tag = parsed.tags[0];
    if (!tag) return false;
    const parent = change.extends || undefined;
    // The tag keeps only the columns its parent does not already give, so a
    // later change to the parent reaches it.
    const inherited = new Map(
      parent
        ? templateColumns(template.templates, parent).map((c) => [c.name, c])
        : []
    );
    const columns = parsed.fields
      .map(({ name, type }) => ({ name, type }))
      .filter((c) => inherited.get(c.name)?.type !== c.type);
    const templates = template.templates.slice();
    const entry = parent ? { tag, extends: parent, columns } : { tag, columns };
    const index = templates.findIndex((t) => t.tag === tag);
    const keep = columns.length > 0 || parent !== undefined;
    if (index >= 0) {
      if (keep) templates[index] = entry;
      else templates.splice(index, 1);
    } else if (keep) templates.push(entry);
    if (!$changeWorkspace(template, { ...template, templates })) return false;
  }
  $writeRecords(node, 'blockTag', parsed.tags, (tag) => tag);
  $writeRecords(node, 'blockField', parsed.fields, (f) => f.name);
  return true;
}

/** The write that moves a card, or undefined when the move is invalid or
 * someone else moved the card first. */
function $cardMove(row: BlockViewRow, value: CardPosition) {
  if (!row.id || !$isOutlineTarget(row)) return;
  const node = $getNodeByKey(row.key);
  const point = position.safeParse(value).data;
  if (!node || !point) return;
  const old = parseJson($getState(node, location), position);
  if (old?.x !== row.position?.x || old?.y !== row.position?.y) return;
  return () => {
    $setState(node, location, JSON.stringify(point));
  };
}

function $changeBoard(change: BoardChange) {
  const moves = (change.cards ?? []).map((card) =>
    $cardMove(card.row, card.value)
  );
  if (moves.includes(undefined) || !$changeBoardElements(change.elements))
    return false;
  for (const move of moves) move?.();
  return true;
}

function $apply(change: Change) {
  if (change.kind === 'note') return $applyNote(change.change);
  if (change.kind === 'workspace')
    return $changeWorkspace(change.before, change.value);
  if (change.kind === 'link' || change.kind === 'unlink')
    return $changeReference(change);
  if (change.kind === 'board') return $changeBoard(change);
  if (change.kind === 'properties')
    return (
      !!change.row.id &&
      $isOutlineTarget(change.row) &&
      $changeProperties(change)
    );
  const move = $cardMove(change.row, change.value);
  move?.();
  return !!move;
}

export function editBlockData(
  editor: LexicalEditor,
  canEdit: () => boolean,
  change: Change
) {
  const allowed = () =>
    editor.isEditable() &&
    canEdit() &&
    editor.getRootElement()?.getAttribute('aria-readonly') !== 'true';
  if (!allowed()) return false;
  let success = false;
  editor.update(
    () => {
      if (allowed()) success = $apply(change);
    },
    {
      discrete: true,
      tag: [
        SKIP_DOM_SELECTION_TAG,
        HISTORY_PUSH_TAG,
        SKIP_SCROLL_INTO_VIEW_TAG,
      ],
    }
  );
  return success;
}

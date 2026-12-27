import {
  $projectRow,
  $readWorkspace,
  type BlockData,
  editBlockData,
  type Workspace,
} from '@app/features/block-md/component/block-data';
import {
  $readMarginNotes,
  noteAnchor,
} from '@app/features/block-md/component/block-notes';
import {
  $readBlockOutline,
  type OutlineBlock,
} from '@app/features/block-md/component/block-outline';
import { $readBlockReferences } from '@app/features/block-md/component/block-references';
import { setEditorStateFromMarkdown } from '@core/component/LexicalMarkdown/utils';
import { $wrapSelectionInMarkNode } from '@lexical/mark';
import { $dfsIterator } from '@lexical/utils';
import {
  $createCommentNode,
  $getCommentMarkText,
} from '@rox-one/lexical-core/nodes/CommentNode';
import {
  $createRangeSelection,
  $isTextNode,
  type LexicalEditor,
} from 'lexical';

// Uses only what the version of 2026-12-21 also has, so that version can write
// the sample: see old-documents.spec.ts.

// The mentioned document has the name every document gets without a storage
// service, so that loading it changes nothing.
const MARKDOWN = `# Project plan

An opening line with **bold**, *italic*, \`code\` and a [link](https://example.com/plan).

## Tasks

- [ ] Draft the outline
- [x] Collect the figures

- Parent item
    - Nested item

1. First step
2. Second step

> A quoted remark

\`\`\`javascript
const total = 1 + 2;
\`\`\`

| Name | Count |
| --- | --- |
| Apples | 3 |

Meet on <m-date-mention>{"date":"2026-12-24T09:00:00.000Z","displayFormat":"Dec 24","mentionUuid":"date-1"}</m-date-mention> with <m-user-mention>{"userId":"macro|sample@example.com","email":"sample@example.com"}</m-user-mention> about <m-document-mention>{"documentId":"00000000-0000-4000-8000-000000000001","blockName":"md","documentName":"No Access","blockParams":{},"collapsed":false}</m-document-mention>

A closing line under discussion`;

const COMMENT_ID = 'comment-1';

const PROPERTIES: Record<string, BlockData> = {
  'Draft the outline': {
    tags: ['task'],
    fields: [
      { name: 'Status', type: 'text', value: 'Doing' },
      { name: 'Due', type: 'date', value: '2026-12-24' },
      { name: 'Hours', type: 'number', value: '2.5' },
      { name: 'Urgent', type: 'checkbox', value: 'true' },
    ],
  },
  'Collect the figures': {
    tags: ['task', 'data'],
    fields: [{ name: 'Status', type: 'text', value: 'Done' }],
  },
};

const WORKSPACE: Workspace = {
  views: [
    {
      name: 'By status',
      config: {
        layout: 'table',
        query: '',
        tag: 'task',
        group: 'field:Status',
        sort: 'field:Due',
        descending: true,
        rules: {
          match: 'all',
          formulas: [{ name: 'Double', expression: '{Hours} * 2' }],
          conditions: [],
        },
      },
    },
    {
      name: 'Whiteboard',
      config: {
        layout: 'board',
        query: '',
        tag: '',
        group: '',
        sort: '',
        descending: false,
      },
    },
  ],
  templates: [
    {
      tag: 'task',
      columns: [
        { name: 'Status', type: 'text' },
        { name: 'Due', type: 'date' },
      ],
    },
  ],
};

function rowReading(editor: LexicalEditor, text: string): OutlineBlock {
  const rows = editor
    .getEditorState()
    .read($readBlockOutline, { editor })
    .filter((row) => row.text === text);
  if (rows.length !== 1) throw new Error(`${rows.length} blocks read ${text}`);
  return rows[0];
}

/** Fills an empty document with one of everything a block can carry. */
export function writeSample(editor: LexicalEditor) {
  const edit = (change: Parameters<typeof editBlockData>[2]) => {
    if (!editBlockData(editor, () => true, change))
      throw new Error(`The ${change.kind} change was refused`);
  };
  setEditorStateFromMarkdown(editor, MARKDOWN);
  editor.update(
    () => {
      for (const { node } of $dfsIterator()) {
        if (!$isTextNode(node)) continue;
        const start = node.getTextContent().indexOf('under discussion');
        if (start < 0) continue;
        const selection = $createRangeSelection();
        selection.anchor.set(node.getKey(), start, 'text');
        selection.focus.set(node.getKey(), node.getTextContentSize(), 'text');
        $wrapSelectionInMarkNode(selection, false, COMMENT_ID, (ids) =>
          $createCommentNode({ ids, threadId: 7, isDraft: false })
        );
        return;
      }
      throw new Error('No text to comment on');
    },
    { discrete: true }
  );
  for (const [text, value] of Object.entries(PROPERTIES)) {
    edit({
      kind: 'properties',
      row: rowReading(editor, text),
      before: { tags: [], fields: [] },
      value,
    });
  }
  edit({
    kind: 'workspace',
    before: { views: [], templates: [] },
    value: WORKSPACE,
  });
  const noted = rowReading(editor, 'Parent item');
  if (!noted.id) throw new Error('The block has no id');
  edit({
    kind: 'note',
    change: {
      row: noted,
      value: {
        id: 'note-1',
        block: noted.id,
        body: 'Check this item',
        anchor: noteAnchor(noted.text, 0, 6),
      },
    },
  });
  edit({
    kind: 'link',
    row: rowReading(editor, 'First step'),
    target: rowReading(editor, 'Second step'),
  });
  edit({
    kind: 'move',
    row: {
      ...rowReading(editor, 'A quoted remark'),
      tags: [],
      fields: {},
    },
    value: { x: 320, y: 480 },
  });
}

// What the nodes store beside their text: styling, list and link state, and what
// each mention points at.
const STORED = [
  'format',
  'tag',
  'listType',
  'checked',
  'language',
  'url',
  'documentId',
  'blockName',
  'userId',
  'email',
  'date',
  'mentionUuid',
] as const;

/** Everything the sample carries, as the features read it. */
export function readSample(editor: LexicalEditor) {
  return editor.getEditorState().read(
    () => {
      const rows = $readBlockOutline();
      const textOf = (id: string) => rows.find((row) => row.id === id)?.text;
      return {
        rows: rows.map((row) => {
          const { id, depth, text, tags, fields, fieldTypes, position } =
            $projectRow(row);
          return { id, depth, text, tags, fields, fieldTypes, position };
        }),
        nodes: [...$dfsIterator()].map(({ node }) => {
          const stored: Record<string, unknown> = { ...node.exportJSON() };
          return {
            type: node.getType(),
            ...Object.fromEntries(
              STORED.filter((key) => stored[key] != null).map((key) => [
                key,
                stored[key],
              ])
            ),
          };
        }),
        workspace: $readWorkspace(),
        notes: $readMarginNotes().map((note) => ({
          block: note.row?.text,
          body: note.entry.body,
        })),
        links: $readBlockReferences(rows).edges.map((edge) => [
          textOf(edge.source),
          textOf(edge.target),
        ]),
        comment: $getCommentMarkText(COMMENT_ID),
      };
    },
    { editor }
  );
}

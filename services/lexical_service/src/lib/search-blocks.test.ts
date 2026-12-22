import '../polyfills/prism';
import { describe, expect, it } from 'bun:test';
import type { SerializedEditorState } from 'lexical';
import { toSearchText } from './convsersions';

const element = {
  version: 1,
  format: '',
  indent: 0,
  direction: null,
};

function text(id: string, value: string) {
  return {
    $: { id },
    type: 'text',
    version: 1,
    text: value,
    format: 0,
    detail: 0,
    mode: 'normal',
    style: '',
  };
}

const tag = JSON.stringify([0, 'Задача']);
const state = JSON.stringify([
  0,
  { name: 'Состояние', type: 'text', value: 'open' },
]);

const document = {
  root: {
    ...element,
    $: { id: 'root-1' },
    type: 'root',
    children: [
      {
        ...element,
        $: { id: 'list-1' },
        type: 'list',
        listType: 'bullet',
        start: 1,
        tag: 'ul',
        children: [
          {
            ...element,
            $: {
              id: 'item-1',
              'blockTag-%22Task%22': tag,
              'blockField-%22State%22': state,
            },
            type: 'listitem',
            value: 1,
            children: [
              text('text-1', 'Write the report'),
              {
                ...element,
                $: { id: 'list-2' },
                type: 'list',
                listType: 'bullet',
                start: 1,
                tag: 'ul',
                children: [
                  {
                    ...element,
                    $: { id: 'item-3' },
                    type: 'listitem',
                    value: 1,
                    children: [text('text-4', 'child keyword')],
                  },
                ],
              },
            ],
          },
          {
            ...element,
            $: { id: 'item-2' },
            type: 'listitem',
            value: 2,
            children: [text('text-2', 'Untagged')],
          },
        ],
      },
      {
        ...element,
        $: { id: 'para-1', 'blockTag-%22Task%22': tag },
        type: 'paragraph',
        textFormat: 0,
        textStyle: '',
        children: [text('text-3', 'Call back')],
      },
    ],
  },
} as unknown as SerializedEditorState;

describe('toSearchText', () => {
  it('lists the blocks under each node that carry tags or fields', () => {
    const nodes = toSearchText(document);
    expect(nodes.map((node) => node.blocks)).toEqual([
      [
        {
          nodeId: 'item-1',
          type: 'listitem',
          text: 'Write the report',
          records: {
            'blockTag-%22Task%22': tag,
            'blockField-%22State%22': state,
          },
        },
      ],
      [
        {
          nodeId: 'para-1',
          type: 'paragraph',
          text: 'Call back',
          records: { 'blockTag-%22Task%22': tag },
        },
      ],
    ]);
  });
});

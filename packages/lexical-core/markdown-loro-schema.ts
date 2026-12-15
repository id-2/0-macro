import { type SchemaType, schema } from '@loro-mirror/core';

const markdownNodeSchema = schema.LoroMap({
  $: schema.LoroMap({} as any, {
    required: false,
  }),
  text: schema.LoroText({
    required: false,
  }),
  ids: schema.LoroList(schema.String(), (idStr) => idStr, {
    required: false,
  }),
  children: schema.LoroMovableList(
    {} as SchemaType,
    (item) => {
      const id = item?.$?.id;
      if (!id) {
        console.error('no id for item', item);
      }
      return id;
    },
    {
      required: false,
    }
  ),
});

markdownNodeSchema.definition.children.itemSchema = markdownNodeSchema;

export const MARKDOWN_LORO_SCHEMA = schema({
  // A snapshot can have populated children but no root metadata. Concurrent
  // first additions must land in the same metadata map.
  root: schema.LoroMap({
    ...markdownNodeSchema.definition,
    $: schema.LoroMap(markdownNodeSchema.definition.$.definition, {
      required: false,
      mergeable: true,
    }),
  }),
});

export type MarkdownLoroSchemaType = typeof MARKDOWN_LORO_SCHEMA;

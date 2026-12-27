export type SearchableNode = {
  nodeId: string;
  /** Plain text search content */
  content: string;
  /** Raw JSON content */
  rawContent: string;
  /** The node's blocks, itself included, that carry tags or fields */
  blocks: SearchableBlock[];
};

/** A block with its `blockTag-*` and `blockField-*` records, as stored. */
export type SearchableBlock = {
  nodeId: string;
  type: string;
  /** The block's own text */
  text: string;
  records: Record<string, string>;
};

export type CognitionNode = {
  nodeId: string;
  type: string;
  /** Markdown text search content */
  content: string;
  /** Raw JSON content */
  rawContent: string;
};

export type GenericNode = {
  type: 'generic';
  nodeId: string;
  content: string;
  tag: string;
};

export type ImageNodeData =
  | { type: 'staticImage'; url: string }
  | { type: 'dssImage'; id: string };

export type NewMdNode = GenericNode | ImageNodeData;

import type { LexicalSession } from './ai-toolkit';
import type { DocumentOp } from './editor';
import { type NodeSnapshot, snapshotNodes } from './effect-report';
import { serializeWithXml } from './utils';

/** The rows and cells of a table, which row and column numbers count on. */
function tableShape(body: string): string {
  return [...body.matchAll(/<(?:tr|th|td)\b[^>]*\bid="([^"]+)"/g)]
    .map((match) => match[1])
    .join(' ');
}

/** The cell at a row and column. Its id outlives a rewrite of its content. */
function cellId(table: string, row: number, col: number): string | undefined {
  for (const [tag] of table.matchAll(/<t[hd]\b[^>]*>/g)) {
    if (tag.includes(` row="${row}"`) && tag.includes(` column="${col}"`))
      return tag.match(/\bid="([^"]+)"/)?.[1];
  }
}

/** What an op discards or counts on without naming it, so a change to it that
 *  the writer has not read would be lost. Ops that find their text (`replace`,
 *  `format`) or only add need no check. */
function dependsOn(
  op: DocumentOp,
  now: NodeSnapshot
): { node: string; table?: boolean }[] {
  switch (op.kind) {
    case 'setText':
    case 'setEquation':
    case 'setImageAlt':
    case 'setImageUrl':
    case 'setVideoUrl':
    case 'setDate':
    case 'setDatabaseQueryView':
    case 'setDatabaseLocation':
    case 'insertInline':
    case 'removeNode':
    case 'removeListItem':
      return [{ node: op.node }];
    case 'setCell': {
      const cell = cellId(now.get(op.table) ?? '', op.row, op.col);
      return [
        { node: op.table, table: true },
        ...(cell ? [{ node: cell }] : []),
      ];
    }
    case 'removeRow':
    case 'removeColumn':
      return [{ node: op.table }];
    case 'addRow':
    case 'addColumn':
      return op.at === undefined ? [] : [{ node: op.table, table: true }];
    default:
      return [];
  }
}

/**
 * The document as its writers last read it.
 *
 * Other people and agents keep editing while a model thinks. This tells an op
 * that would discard a change its writer never saw from one that means to.
 */
export class SeenDocument {
  /** What only this writer has read since. */
  private readonly own: NodeSnapshot = new Map();

  private constructor(
    private readonly session: LexicalSession,
    private shared: NodeSnapshot
  ) {}

  static of(session: LexicalSession): SeenDocument {
    return new SeenDocument(session, read(session));
  }

  /** Another writer of the same edit: it sees what this edit changes, but
   *  re-reads for itself. */
  forWriter(): SeenDocument {
    return new SeenDocument(this.session, this.shared);
  }

  /** The edit was just shown the current document. Writers already at work
   *  keep the version their instruction was written for. */
  refresh(): void {
    this.shared = read(this.session);
  }

  /** This writer was just shown the current document. */
  refreshOwn(): void {
    for (const [id, body] of read(this.session)) this.own.set(id, body);
  }

  /** This edit itself took the document from `before` to `after`. A node with
   *  a change its writer has not read stays unread. */
  wrote(before: NodeSnapshot, after: NodeSnapshot): void {
    for (const [id, body] of after) {
      const old = before.get(id);
      if (old === body || (old !== undefined && this.seen(id) !== old))
        continue;
      this.own.set(id, body);
      this.shared.set(id, body);
    }
  }

  private seen(id: string): string | undefined {
    return this.own.get(id) ?? this.shared.get(id);
  }

  /** Why `ops` would discard a change the writer has not read, or undefined.
   *  The message shows the current text, so afterwards it has been read. */
  unread(ops: readonly DocumentOp[]): string | undefined {
    const now = read(this.session);
    const changed = new Map<string, string>();
    for (const op of ops) {
      for (const { node, table } of dependsOn(op, now)) {
        const seen = this.seen(node);
        const current = now.get(node);
        // Not in the document yet, or gone: applying the op reports that.
        if (seen === undefined || current === undefined) continue;
        const same = table
          ? tableShape(seen) === tableShape(current)
          : seen === current;
        if (!same) changed.set(node, current);
      }
    }
    if (changed.size === 0) return undefined;
    for (const [id, body] of changed) this.own.set(id, body);
    return (
      'someone else changed this since you read it, so nothing was applied. ' +
      'It now reads:\n\n' +
      `${[...changed.values()].join('\n')}\n\n` +
      'Do the edit again on this version and keep their change, unless the request replaces it.'
    );
  }
}

function read(session: LexicalSession): NodeSnapshot {
  return snapshotNodes(serializeWithXml(session));
}

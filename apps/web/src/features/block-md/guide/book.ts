/**
 * A folder read as a book: its Markdown documents are chapters, its subfolders
 * are sections holding more chapters. The model is pure so ordering and
 * reading order can be tested without the storage service.
 */

export type BookChapter = {
  kind: 'chapter';
  id: string;
  name: string;
};

export type BookSection = {
  kind: 'section';
  id: string;
  name: string;
  children: BookNode[];
};

export type BookNode = BookChapter | BookSection;

export type Book = {
  id: string;
  name: string;
  children: BookNode[];
  /** Whether the folder tree was too large to read in full. */
  truncated?: boolean;
};

/** One entry of a folder listing, already reduced to what a book needs. */
export type BookEntry =
  | { kind: 'chapter'; id: string; name: string; parentId: string }
  | { kind: 'section'; id: string; name: string; parentId: string };

const collator = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
});

/**
 * Chapters and sections read in natural name order, so "2 Setup" comes before
 * "10 Deploy" and authors can number chapters without zero padding. Folders
 * and documents interleave by name; on an equal name a chapter comes before a
 * section, and the id breaks the remaining ties so the order is stable.
 */
export function compareBookNodes(
  a: Pick<BookNode, 'kind' | 'id' | 'name'>,
  b: Pick<BookNode, 'kind' | 'id' | 'name'>
): number {
  const byName = collator.compare(a.name.trim(), b.name.trim());
  if (byName !== 0) return byName;
  if (a.kind !== b.kind) return a.kind === 'chapter' ? -1 : 1;
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
}

/**
 * Builds the chapter tree of `root` from a flat listing. Chapters the reader
 * cannot open (`readable` returns false) are left out, and so are sections
 * left without any readable chapter, so the tree never reveals a page the
 * reader has lost access to.
 */
export function buildBook(
  root: { id: string; name: string },
  entries: readonly BookEntry[],
  readable: (chapterId: string) => boolean
): Book {
  const byParent = new Map<string, BookEntry[]>();
  for (const entry of entries) {
    const siblings = byParent.get(entry.parentId);
    if (siblings) siblings.push(entry);
    else byParent.set(entry.parentId, [entry]);
  }

  const visited = new Set<string>([root.id]);
  const childrenOf = (parentId: string): BookNode[] => {
    const nodes: BookNode[] = [];
    for (const entry of byParent.get(parentId) ?? []) {
      if (entry.kind === 'chapter') {
        if (readable(entry.id))
          nodes.push({ kind: 'chapter', id: entry.id, name: entry.name });
        continue;
      }
      // A listing that loops back to an ancestor would recurse forever.
      if (visited.has(entry.id)) continue;
      visited.add(entry.id);
      const children = childrenOf(entry.id);
      if (children.length > 0)
        nodes.push({
          kind: 'section',
          id: entry.id,
          name: entry.name,
          children,
        });
    }
    return nodes.sort(compareBookNodes);
  };

  return { id: root.id, name: root.name, children: childrenOf(root.id) };
}

/** Every chapter in reading order: depth first, in the tree's order. */
export function readingOrder(nodes: readonly BookNode[]): BookChapter[] {
  return nodes.flatMap((node) =>
    node.kind === 'chapter' ? [node] : readingOrder(node.children)
  );
}

/** The chapters before and after `chapterId`, if it is in the book. */
export function chapterNeighbours(
  order: readonly BookChapter[],
  chapterId: string
): { previous?: BookChapter; next?: BookChapter } {
  const index = order.findIndex((chapter) => chapter.id === chapterId);
  if (index < 0) return {};
  return { previous: order[index - 1], next: order[index + 1] };
}

/**
 * The tree narrowed to chapters whose name contains every word of `query`,
 * keeping the sections on the way to them. An empty query keeps everything.
 */
export function filterBook(
  nodes: readonly BookNode[],
  query: string
): BookNode[] {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...nodes];
  const matches = (name: string) => {
    const lower = name.toLocaleLowerCase();
    return words.every((word) => lower.includes(word));
  };
  return nodes.flatMap((node): BookNode[] => {
    if (node.kind === 'chapter') return matches(node.name) ? [node] : [];
    if (matches(node.name)) return [node];
    const children = filterBook(node.children, query);
    return children.length > 0 ? [{ ...node, children }] : [];
  });
}

/** The ids of the sections that contain `chapterId`, outermost first. */
export function sectionPath(
  nodes: readonly BookNode[],
  chapterId: string
): string[] | undefined {
  for (const node of nodes) {
    if (node.kind === 'chapter') {
      if (node.id === chapterId) return [];
      continue;
    }
    const path = sectionPath(node.children, chapterId);
    if (path) return [node.id, ...path];
  }
  return undefined;
}

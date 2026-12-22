import { describe, expect, it } from 'vitest';
import {
  type BookEntry,
  buildBook,
  chapterNeighbours,
  filterBook,
  readingOrder,
  sectionPath,
} from './book';

const root = { id: 'root', name: 'Handbook' };

const chapter = (id: string, name: string, parentId = 'root'): BookEntry => ({
  kind: 'chapter',
  id,
  name,
  parentId,
});
const section = (id: string, name: string, parentId = 'root'): BookEntry => ({
  kind: 'section',
  id,
  name,
  parentId,
});

const everyone = () => true;

describe('buildBook', () => {
  it('orders chapters by their numbers, not character by character', () => {
    const book = buildBook(
      root,
      [
        chapter('c10', '10 Deploy'),
        chapter('c2', '2 Setup'),
        chapter('c1', '1 Introduction'),
      ],
      everyone
    );

    expect(readingOrder(book.children).map((c) => c.name)).toEqual([
      '1 Introduction',
      '2 Setup',
      '10 Deploy',
    ]);
  });

  it('reads a section where its name sorts, depth first', () => {
    const book = buildBook(
      root,
      [
        chapter('c3', '3 Operations'),
        section('s2', '2 Guides'),
        chapter('c1', '1 Overview'),
        chapter('g2', '2.2 Second guide', 's2'),
        chapter('g1', '2.1 First guide', 's2'),
      ],
      everyone
    );

    expect(readingOrder(book.children).map((c) => c.id)).toEqual([
      'c1',
      'g1',
      'g2',
      'c3',
    ]);
  });

  it('puts a chapter before a section of the same name and stays stable', () => {
    const entries = [
      section('s', 'Appendix'),
      chapter('b', 'Appendix'),
      chapter('a', 'appendix'),
      chapter('inner', 'Tables', 's'),
    ];
    const first = buildBook(root, entries, everyone);
    const second = buildBook(root, [...entries].reverse(), everyone);

    expect(readingOrder(first.children).map((c) => c.id)).toEqual([
      'a',
      'b',
      'inner',
    ]);
    expect(second).toEqual(first);
  });

  it('leaves out chapters the reader cannot open and sections left empty', () => {
    const revoked = new Set(['secret', 'hidden-only']);
    const book = buildBook(
      root,
      [
        chapter('open', '1 Open'),
        chapter('secret', '2 Secret'),
        chapter('next', '3 Next'),
        section('private', '4 Private'),
        chapter('hidden-only', 'Only page', 'private'),
      ],
      (id) => !revoked.has(id)
    );

    expect(book.children.map((node) => node.id)).toEqual(['open', 'next']);
    expect(chapterNeighbours(readingOrder(book.children), 'open')).toEqual({
      previous: undefined,
      next: { kind: 'chapter', id: 'next', name: '3 Next' },
    });
  });

  it('does not loop on a listing that names an ancestor as a child', () => {
    const book = buildBook(
      root,
      [
        section('a', 'A'),
        chapter('in-a', 'Page', 'a'),
        section('root', 'Loop', 'a'),
      ],
      everyone
    );

    expect(readingOrder(book.children).map((c) => c.id)).toEqual(['in-a']);
  });
});

describe('chapterNeighbours', () => {
  const order = readingOrder(
    buildBook(
      root,
      [chapter('a', '1'), chapter('b', '2'), chapter('c', '3')],
      everyone
    ).children
  );

  it('finds the previous and next chapter', () => {
    expect(chapterNeighbours(order, 'b')).toEqual({
      previous: order[0],
      next: order[2],
    });
  });

  it('offers no neighbours for a page outside the book', () => {
    expect(chapterNeighbours(order, 'gone')).toEqual({});
  });
});

describe('filterBook', () => {
  const book = buildBook(
    root,
    [
      chapter('intro', 'Getting started'),
      section('ops', 'Operations'),
      chapter('deploy', 'Deploy to staging', 'ops'),
      chapter('backup', 'Backups', 'ops'),
    ],
    everyone
  );

  it('keeps matching chapters with the sections leading to them', () => {
    expect(filterBook(book.children, 'staging deploy')).toEqual([
      {
        kind: 'section',
        id: 'ops',
        name: 'Operations',
        children: [
          { kind: 'chapter', id: 'deploy', name: 'Deploy to staging' },
        ],
      },
    ]);
  });

  it('keeps a whole section whose own name matches', () => {
    expect(filterBook(book.children, 'operations')).toEqual([
      book.children.find((node) => node.id === 'ops'),
    ]);
  });

  it('keeps everything for an empty query', () => {
    expect(filterBook(book.children, '  ')).toEqual(book.children);
  });
});

describe('sectionPath', () => {
  it('lists the sections containing a chapter', () => {
    const book = buildBook(
      root,
      [
        section('outer', 'Outer'),
        section('inner', 'Inner', 'outer'),
        chapter('deep', 'Deep', 'inner'),
        chapter('top', 'Top'),
      ],
      everyone
    );

    expect(sectionPath(book.children, 'deep')).toEqual(['outer', 'inner']);
    expect(sectionPath(book.children, 'top')).toEqual([]);
    expect(sectionPath(book.children, 'missing')).toBeUndefined();
  });
});

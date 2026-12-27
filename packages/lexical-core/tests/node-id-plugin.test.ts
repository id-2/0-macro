import {
  $createParagraphNode,
  $createTextNode,
  $getRoot,
  createEditor,
} from 'lexical';
import { describe, expect, it } from 'vitest';
import { SupportedNodeTypes } from '../node-list';
import {
  $assertId,
  $getId,
  $setId,
  type NodeIdMappings,
  nodeIdPlugin,
} from '../plugins/nodeIdPlugin';

describe('nodeIdPlugin', () => {
  it('unmaps every node destroyed in one update', () => {
    const editor = createEditor({
      nodes: SupportedNodeTypes,
      onError: (error) => {
        throw error;
      },
    });
    editor.setRootElement(document.createElement('div'));
    const mappings: NodeIdMappings = {
      idToNodeKeyMap: new Map(),
      nodeKeyToIdMap: new Map(),
    };
    nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor);

    editor.update(
      () => {
        $getRoot().append(
          $createParagraphNode().append($createTextNode('one')),
          $createParagraphNode().append($createTextNode('two')),
          $createParagraphNode().append($createTextNode('three'))
        );
      },
      { discrete: true }
    );
    const ids = editor.read(() =>
      $getRoot()
        .getChildren()
        .flatMap((paragraph) => [paragraph, ...paragraph.getChildren()])
        .map((node) => $getId(node))
    );
    expect(ids).toHaveLength(6);
    for (const id of ids) expect(mappings.idToNodeKeyMap.has(id!)).toBe(true);

    editor.update(
      () => {
        $getRoot().clear().append($createParagraphNode());
      },
      { discrete: true }
    );

    for (const id of ids) expect(mappings.idToNodeKeyMap.has(id!)).toBe(false);
  });

  it('lets a node that replaces another keep its id', () => {
    const editor = createEditor({
      nodes: SupportedNodeTypes,
      onError: (error) => {
        throw error;
      },
    });
    editor.setRootElement(document.createElement('div'));
    const mappings: NodeIdMappings = {
      idToNodeKeyMap: new Map(),
      nodeKeyToIdMap: new Map(),
    };
    nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor);

    let id = '';
    editor.update(
      () => {
        const paragraph = $createParagraphNode();
        $getRoot().append(paragraph);
        id = $assertId(paragraph, 11);
      },
      { discrete: true }
    );
    editor.update(
      () => {
        const first = $getRoot().getFirstChildOrThrow();
        const next = $createParagraphNode();
        $setId(next, id);
        first.replace(next);
      },
      { discrete: true }
    );

    const key = editor.read(() => $getRoot().getFirstChildOrThrow().getKey());
    expect(editor.read(() => $getId($getRoot().getFirstChildOrThrow()))).toBe(
      id
    );
    expect(mappings.idToNodeKeyMap.get(id)).toBe(key);
  });

  it('gives a pasted duplicate a new id', () => {
    const editor = createEditor({
      nodes: SupportedNodeTypes,
      onError: (error) => {
        throw error;
      },
    });
    editor.setRootElement(document.createElement('div'));
    const mappings: NodeIdMappings = {
      idToNodeKeyMap: new Map(),
      nodeKeyToIdMap: new Map(),
    };
    nodeIdPlugin({ nodes: SupportedNodeTypes, mappings })(editor);

    let id = '';
    editor.update(
      () => {
        const paragraph = $createParagraphNode();
        $getRoot().append(paragraph);
        id = $assertId(paragraph, 11);
      },
      { discrete: true }
    );
    editor.update(
      () => {
        const copy = $createParagraphNode();
        $setId(copy, id);
        $getRoot().append(copy);
      },
      { discrete: true }
    );

    const ids = editor.read(() =>
      $getRoot()
        .getChildren()
        .map((node) => $getId(node))
    );
    expect(ids[0]).toBe(id);
    expect(ids[1]).not.toBe(id);
  });
});

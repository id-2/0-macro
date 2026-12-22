import { describe, expect, it } from 'vitest';
import {
  annotateSourcePaths,
  applyTextCommit,
  buildDeckSrcdoc,
  textCommitOf,
} from './deck-source';

const DECK =
  '<!doctype html><html><head><title>Deck</title></head><body><section><h1>Old title</h1><p>Body</p></section></body></html>';

describe('Open Design deck source', () => {
  it('maps a frame text edit back to the stored HTML without editor markup', () => {
    const annotated = annotateSourcePaths(DECK);
    const id = /<h1 data-od-source-path="([^"]+)"/.exec(annotated)?.[1];
    expect(id).toBeDefined();
    const saved = applyTextCommit(DECK, {
      id: id as string,
      value: 'New title',
    });
    expect(saved).toContain('<h1>New title</h1>');
    expect(saved).toContain('<p>Body</p>');
    expect(saved).not.toContain('data-od-');
  });

  it('injects the bridge before </body> and edits only when editable', () => {
    const editable = buildDeckSrcdoc(DECK, true);
    expect(editable).toContain('data-od-edit-bridge');
    expect(editable.indexOf('data-od-edit-bridge')).toBeLessThan(
      editable.lastIndexOf('</body>')
    );
    expect(editable).toContain('var enabled = true;');
    expect(buildDeckSrcdoc(DECK, false)).toContain('var enabled = false;');
    const frame = new DOMParser().parseFromString(
      buildDeckSrcdoc(`<!-- <head> -->${DECK}`, true),
      'text/html'
    );
    expect(frame.head.firstElementChild?.getAttribute('content')).toBe(
      "connect-src 'none'; form-action 'none'"
    );
  });

  it('accepts only well-formed text commits', () => {
    expect(
      textCommitOf({ type: 'od-edit-text-commit', id: 'a', value: 'b' })
    ).toEqual({ id: 'a', value: 'b' });
    expect(
      textCommitOf({ type: 'od-edit-text-commit', id: 1, value: 'b' })
    ).toBeUndefined();
    expect(textCommitOf({ type: 'od-edit-hover' })).toBeUndefined();
    expect(textCommitOf('od-edit-text-commit')).toBeUndefined();
  });
});

// The deck an Open Design editor frame shows, built from the stored HTML.
// `annotateSourcePaths`, `sourcePathForElement` and `serializeHtmlDocument`
// adapt upstream apps/web/src/runtime/srcdoc.ts (Apache-2.0); see
// vendor/open-design/VENDORED.md.

import {
  buildManualEditBridge,
  buildManualEditBridgeStyle,
  MANUAL_EDIT_DISCOVERY_SELECTOR,
  MANUAL_EDIT_SOURCE_PATH_ATTR,
} from './vendor/open-design/bridge';
import { applyManualEditPatch } from './vendor/open-design/source-patches';

/** A text edit the frame committed: element source path and its new text. */
export type TextCommit = { id: string; value: string };

function sourcePathForElement(el: Element): string {
  const parts: number[] = [];
  let node: Element | null = el;
  while (node && node !== node.ownerDocument.body) {
    const parent: Element | null = node.parentElement;
    if (!parent) break;
    parts.unshift(Array.prototype.indexOf.call(parent.children, node));
    node = parent;
  }
  return parts.length ? `path-${parts.join('-')}` : '';
}

function serializeHtmlDocument(doc: Document): string {
  const doctype = doc.doctype ? '<!doctype html>\n' : '';
  return `${doctype}${doc.documentElement.outerHTML}`;
}

/** The parsed deck with every editable element marked with its source path. */
function annotatedDeck(source: string): Document {
  const parsed = new DOMParser().parseFromString(source, 'text/html');
  for (const el of parsed.body.querySelectorAll(
    MANUAL_EDIT_DISCOVERY_SELECTOR
  )) {
    if (el.hasAttribute(MANUAL_EDIT_SOURCE_PATH_ATTR)) continue;
    const path = sourcePathForElement(el);
    if (path) el.setAttribute(MANUAL_EDIT_SOURCE_PATH_ATTR, path);
  }
  return parsed;
}

/** Marks every editable element with its source path, so a frame edit maps back to the stored HTML. */
export function annotateSourcePaths(source: string): string {
  return serializeHtmlDocument(annotatedDeck(source));
}

/**
 * Deck scripts may load fonts, styles, images and scripts, but may not send
 * requests or submit forms: what they read in the frame cannot leave it that way.
 */
const DECK_CSP = "connect-src 'none'; form-action 'none'";

/**
 * The frame document: the deck, annotated, under {@link DECK_CSP}, with the
 * edit bridge before `</body>`. The bridge edits only when `editable`.
 */
export function buildDeckSrcdoc(source: string, editable: boolean): string {
  const parsed = annotatedDeck(source);
  const csp = parsed.createElement('meta');
  csp.httpEquiv = 'Content-Security-Policy';
  csp.content = DECK_CSP;
  parsed.head.prepend(csp);
  const annotated = serializeHtmlDocument(parsed);
  const bridge = `${buildManualEditBridgeStyle()}${buildManualEditBridge(editable)}`;
  const end = annotated.lastIndexOf('</body>');
  return end === -1
    ? `${annotated}${bridge}`
    : `${annotated.slice(0, end)}${bridge}${annotated.slice(end)}`;
}

/** The text commit in a frame message, or undefined for any other message. */
export function textCommitOf(data: unknown): TextCommit | undefined {
  if (typeof data !== 'object' || data === null) return;
  const message = data as Record<string, unknown>;
  if (
    message.type !== 'od-edit-text-commit' ||
    typeof message.id !== 'string' ||
    typeof message.value !== 'string'
  )
    return;
  return { id: message.id, value: message.value };
}

/** Whether a text edit is open in the frame, or undefined for any other message. */
export function textSessionOf(data: unknown): boolean | undefined {
  if (typeof data !== 'object' || data === null) return;
  const message = data as Record<string, unknown>;
  if (
    message.type !== 'od-edit-text-session' ||
    typeof message.active !== 'boolean'
  )
    return;
  return message.active;
}

/** The stored HTML with one text edit applied, or undefined when the element is not found. */
export function applyTextCommit(
  source: string,
  commit: TextCommit
): string | undefined {
  const result = applyManualEditPatch(source, {
    id: commit.id,
    kind: 'set-text',
    value: commit.value,
  });
  return result.ok ? result.source : undefined;
}

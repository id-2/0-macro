import { $convertToMarkdownString } from '@lexical/markdown';
import { $createQuoteNode } from '@lexical/rich-text';
import { INTERNAL_TRANSFORMERS } from '@rox-one/lexical-core';
import { Telemetry } from '@rox-one/observability';
import type { DocumentObjectKind } from '@service-storage/client';
import type { CreateKbRecordCommand } from '@service-storage/generated/schemas/createKbRecordCommand';
import {
  $createLineBreakNode,
  $createParagraphNode,
  $createTextNode,
} from 'lexical';
import type { Result } from 'neverthrow';

const TITLE_LENGTH = 70;

/** A quote card's name: the start of the quoted text, on one line. */
export function quoteCardTitle(text: string) {
  const line = text.replace(/\s+/g, ' ').trim();
  return line.length > TITLE_LENGTH
    ? `${line.slice(0, TITLE_LENGTH).trimEnd()}…`
    : line;
}

/** The quoted text as a markdown quote, its own markdown characters escaped.
 * Runs inside an `editor.update`, whose document it leaves alone. */
export function $quoteMarkdown(text: string) {
  const quote = $createQuoteNode();
  text
    .trim()
    .split(/\n+/)
    .forEach((line, index) => {
      if (index > 0) quote.append($createLineBreakNode());
      quote.append($createTextNode(line));
    });
  return $convertToMarkdownString(
    [...INTERNAL_TRANSFORMERS],
    $createParagraphNode().append(quote)
  );
}

/** What saving a quote card needs, taken from the selection. */
export interface QuoteCardSource {
  documentId: string;
  /** The block the quoted text starts in. */
  block: { nodeId: string; kind: DocumentObjectKind };
  text: string;
  markdown: string;
}

/** The writes saving a quote card makes. */
export interface QuoteCardServices {
  registerBlock(
    documentId: string,
    block: QuoteCardSource['block']
  ): Promise<Result<{ objectId: string }, unknown>>;
  createDocument(args: {
    title: string;
    content: string;
    source: string;
  }): Promise<string | undefined>;
  captureRecord(body: CreateKbRecordCommand): Promise<Result<unknown, unknown>>;
  deleteDocument(args: {
    documentId: string;
  }): Promise<Result<unknown, unknown>>;
  refreshLibrary(): Promise<unknown>;
}

/**
 * Save quoted text as a card in the Knowledge Base: a document of its own that
 * links back to the block it was quoted from. Returns the card's id, or
 * undefined when it could not be saved; the document made for it is removed.
 */
export function saveQuoteCard(
  source: QuoteCardSource,
  services: QuoteCardServices
): Promise<string | undefined> {
  return Telemetry.span('kb.quote_card.save', async (span) => {
    span.setAttr('document.id', source.documentId);
    const object = await span.span('kb.quote_card.register_block', () =>
      services.registerBlock(source.documentId, source.block)
    );
    if (object.isErr()) {
      span.error(object.error);
      return;
    }
    const sourceObjectId = object.value.objectId;
    span.setAttr('document_object.id', sourceObjectId);
    const cardId = await span.span('kb.quote_card.create_document', () =>
      services.createDocument({
        title: quoteCardTitle(source.text),
        content: source.markdown,
        source: 'quote_card',
      })
    );
    if (!cardId) {
      span.error('the quote card document was not created');
      return;
    }
    span.setAttr('kb.record_id', cardId);
    const record = await span.span('kb.quote_card.capture', () =>
      services.captureRecord({
        documentId: cardId,
        fileType: 'md',
        content: source.text,
        captureSource: 'quick_capture',
        sourceObjectId,
      })
    );
    if (record.isErr()) {
      span.error(record.error);
      const removed = await span.span('kb.quote_card.remove_document', () =>
        services.deleteDocument({ documentId: cardId })
      );
      span.setAttr('kb.quote_card.document_removed', removed.isOk());
      return;
    }
    await span.run(() => services.refreshLibrary());
    return cardId;
  });
}

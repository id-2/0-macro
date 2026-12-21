import { describe, expect, it } from 'vitest';
import {
  parseKbInlineTokens,
  parseKbMarkdown,
  resolveBlobDownloadMime,
  resolveKbPreviewKind,
} from './kb-preview';

describe('KB rich preview mode resolution and safe Markdown parser', () => {
  it('resolves PDF, image, Markdown, EML, and plain-text fallback modes', () => {
    expect(
      resolveKbPreviewKind({
        fileType: 'pdf',
        mimeType: 'application/pdf',
        uploaded: true,
      })
    ).toBe('pdf');

    // Unuploaded PDF degrades cleanly to extracted plain-text preview
    expect(
      resolveKbPreviewKind({
        fileType: 'pdf',
        mimeType: 'application/pdf',
        uploaded: false,
      })
    ).toBe('text');

    expect(
      resolveKbPreviewKind({
        fileType: 'png',
        mimeType: 'image/png',
        uploaded: true,
      })
    ).toBe('image');

    expect(
      resolveKbPreviewKind({
        fileType: 'webp',
        uploaded: true,
      })
    ).toBe('image');

    expect(
      resolveKbPreviewKind({
        fileType: 'md',
        uploaded: false,
      })
    ).toBe('markdown');

    expect(
      resolveKbPreviewKind({
        fileType: 'eml',
        hasEmlHeaders: true,
      })
    ).toBe('eml');

    expect(resolveBlobDownloadMime('pdf', null)).toBe('application/pdf');
    expect(resolveBlobDownloadMime('png', 'image/png; charset=binary')).toBe(
      'image/png'
    );
  });

  it('parses Markdown blocks and inline tokens while neutralizing unsafe URLs', () => {
    const md = [
      '# Vector Architecture',
      '',
      'See [Spec](rox://kb/doc_42), bare rox://kb/doc_99, and [Evil](javascript:alert(1)).',
      '',
      '- **Fast** HNSW index',
      '- `1536` dimensions',
      '',
      '```rust',
      'let dims = 1536;',
      '```',
    ].join('\n');

    const blocks = parseKbMarkdown(md);
    expect(blocks.map((b) => b.kind)).toEqual([
      'heading',
      'paragraph',
      'unordered-list',
      'code',
    ]);

    const inlines = parseKbInlineTokens(
      'Open [Note](rox://kb/doc_42) or [Docs](https://rox.one/docs) or [Bad](javascript:void(0))'
    );
    expect(inlines).toEqual([
      { kind: 'text', text: 'Open ' },
      {
        kind: 'kb-link',
        label: 'Note',
        recordId: 'doc_42',
        uri: 'rox://kb/doc_42',
      },
      { kind: 'text', text: ' or ' },
      {
        kind: 'external-link',
        label: 'Docs',
        href: 'https://rox.one/docs',
      },
      { kind: 'text', text: ' or ' },
      { kind: 'text', text: 'Bad' },
    ]);
  });
});

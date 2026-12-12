import { describe, expect, it } from 'vitest';
import {
  fileToCreateKbRecordCommand,
  MAX_KB_FILE_CAPTURE_BYTES,
  parseCommaList,
} from './file-capture';

describe('file-capture', () => {
  it('encodes markdown, html, eml, and binary pdf/png files cleanly', async () => {
    const md = new File(['# Notes\nHello rox://kb/rec_1'], 'notes.md', {
      type: 'text/markdown',
    });
    const html = new File(['<p>Clipped <b>HTML</b></p>'], 'article.htm', {
      type: 'text/html',
    });
    const eml = new File(
      ['Subject: Demo\nFrom: a@example.com\n\nBody'],
      'thread.eml',
      { type: 'message/rfc822' }
    );
    const pdfBytes = new Uint8Array([0x25, 0x50, 0x44, 0x46]);
    const pdf = new File([pdfBytes], 'spec.pdf', {
      type: 'application/pdf',
    });
    const pngBytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47]);
    const png = new File([pngBytes], 'diagram.png', {
      type: 'image/png',
    });

    const mdCmd = await fileToCreateKbRecordCommand(md, { databaseId: 'db-1' });
    expect(mdCmd.fileType).toBe('md');
    expect(mdCmd.content).toContain('Hello');
    expect(mdCmd.databaseId).toBe('db-1');

    const htmlCmd = await fileToCreateKbRecordCommand(html);
    expect(htmlCmd.fileType).toBe('html');
    expect(htmlCmd.html).toBe('<p>Clipped <b>HTML</b></p>');

    const emlCmd = await fileToCreateKbRecordCommand(eml);
    expect(emlCmd.fileType).toBe('eml');
    expect(emlCmd.captureSource).toBe('mail_forward');
    expect(emlCmd.rawEml).toContain('Subject: Demo');

    const pdfCmd = await fileToCreateKbRecordCommand(pdf, {
      captureSource: 'drag_drop',
    });
    expect(pdfCmd.fileType).toBe('pdf');
    expect(pdfCmd.captureSource).toBe('drag_drop');
    expect(pdfCmd.contentBase64).toBe(btoa(String.fromCharCode(...pdfBytes)));

    const pngCmd = await fileToCreateKbRecordCommand(png);
    expect(pngCmd.fileType).toBe('png');
    expect(pngCmd.contentBase64).toBe(btoa(String.fromCharCode(...pngBytes)));
  });

  it('splits comma-separated tag lists cleanly', () => {
    expect(parseCommaList(' research, architecture , , rust ')).toEqual([
      'research',
      'architecture',
      'rust',
    ]);
  });

  it('treats extensionless files as binary bin payloads and rejects oversized files', async () => {
    const raw = new File([new Uint8Array([0x00, 0x01, 0x02])], 'README', {
      type: 'application/octet-stream',
    });
    const rawCmd = await fileToCreateKbRecordCommand(raw);
    expect(rawCmd.fileType).toBe('bin');
    expect(typeof rawCmd.contentBase64).toBe('string');

    const huge = new File(
      [new Uint8Array(MAX_KB_FILE_CAPTURE_BYTES + 1)],
      'huge.bin',
      { type: 'application/octet-stream' }
    );
    await expect(fileToCreateKbRecordCommand(huge)).rejects.toThrow(/10 MiB/);

    // Invalid UTF-8 bytes expand into 3-byte U+FFFD replacement chars on decode.
    const invalidUtf8 = new Uint8Array(
      Math.floor(MAX_KB_FILE_CAPTURE_BYTES / 2)
    ).fill(0xff);
    const expandedText = new File([invalidUtf8], 'expanded.txt', {
      type: 'text/plain',
    });
    await expect(fileToCreateKbRecordCommand(expandedText)).rejects.toThrow(
      /10 MiB/
    );
  });
});

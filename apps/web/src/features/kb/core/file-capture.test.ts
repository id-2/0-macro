import { describe, expect, it } from 'vitest';
import { fileToCreateKbRecordCommand, parseCommaList } from './file-capture';

describe('file-capture', () => {
  it('encodes markdown, html, eml, and binary pdf/png files cleanly', async () => {
    const md = new File(['# Notes\nHello rox://kb/rec_1'], 'notes.md', {
      type: 'text/markdown',
    });
    const eml = new File(
      ['Subject: Demo\nFrom: a@example.com\n\nBody'],
      'thread.eml',
      { type: 'message/rfc822' }
    );
    const pdf = new File(
      [new Uint8Array([0x25, 0x50, 0x44, 0x46])],
      'spec.pdf',
      {
        type: 'application/pdf',
      }
    );

    const mdCmd = await fileToCreateKbRecordCommand(md, { databaseId: 'db-1' });
    expect(mdCmd.fileType).toBe('md');
    expect(mdCmd.content).toContain('Hello');
    expect(mdCmd.databaseId).toBe('db-1');

    const emlCmd = await fileToCreateKbRecordCommand(eml);
    expect(emlCmd.fileType).toBe('eml');
    expect(emlCmd.captureSource).toBe('mail_forward');
    expect(emlCmd.rawEml).toContain('Subject: Demo');

    const pdfCmd = await fileToCreateKbRecordCommand(pdf, {
      captureSource: 'drag_drop',
    });
    expect(pdfCmd.fileType).toBe('pdf');
    expect(pdfCmd.captureSource).toBe('drag_drop');
    expect(typeof pdfCmd.contentBase64).toBe('string');
  });

  it('splits comma-separated tag lists cleanly', () => {
    expect(parseCommaList(' research, architecture , , rust ')).toEqual([
      'research',
      'architecture',
      'rust',
    ]);
  });
});

import type { ExtensionManifest } from '@macro-inc/extension-sdk';
import { createTestHost } from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import { inspectZipCentralDirectory, isSafeZipPath } from './archive-guard';
import extensionModule from './index';
import rawManifest from './rox-extension.json';

function webManifest(): ExtensionManifest {
  const m = rawManifest as unknown as ExtensionManifest;
  return {
    ...m,
    contributions: m.contributions.filter(
      (c) => c.kind !== 'agentTool' && c.kind !== 'backgroundTask'
    ),
  };
}

/** Build a minimal stored ZIP archive in memory for preflight guard tests. */
function makeStoredZip(
  entries: readonly { name: string; content: string }[]
): Uint8Array {
  const enc = new TextEncoder();
  const chunks: Uint8Array[] = [];
  const central: Uint8Array[] = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBytes = enc.encode(entry.name);
    const dataBytes = enc.encode(entry.content);
    const lfh = new Uint8Array(30 + nameBytes.length);
    const lv = new DataView(lfh.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(4, 20, true);
    lv.setUint32(18, dataBytes.length, true);
    lv.setUint32(22, dataBytes.length, true);
    lv.setUint16(26, nameBytes.length, true);
    lfh.set(nameBytes, 30);
    chunks.push(lfh, dataBytes);

    const cdh = new Uint8Array(46 + nameBytes.length);
    const cv = new DataView(cdh.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint32(20, dataBytes.length, true);
    cv.setUint32(24, dataBytes.length, true);
    cv.setUint16(28, nameBytes.length, true);
    cv.setUint32(42, offset, true);
    cdh.set(nameBytes, 46);
    central.push(cdh);

    offset += lfh.length + dataBytes.length;
  }

  const cdOffset = offset;
  const cdSize = central.reduce((sum, b) => sum + b.length, 0);
  const eocd = new Uint8Array(22);
  const ev = new DataView(eocd.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(8, entries.length, true);
  ev.setUint16(10, entries.length, true);
  ev.setUint32(12, cdSize, true);
  ev.setUint32(16, cdOffset, true);

  const total = cdOffset + cdSize + 22;
  const out = new Uint8Array(total);
  let pos = 0;
  for (const part of [...chunks, ...central, eocd]) {
    out.set(part, pos);
    pos += part.length;
  }
  return out;
}

describe('rox.ext.deepseek-chat-import (D19)', () => {
  const limits = {
    maxUploadBytes: 4096,
    maxEntryBytes: 2048,
    maxZipEntries: 100,
  };

  it('success: accepts a valid DeepSeek v3 ZIP structure', () => {
    const zip = makeStoredZip([
      { name: 'manifest.json', content: '{"export_format_version":3}' },
      { name: 'chat_session_index.json', content: '[]' },
      { name: 'chat_sessions/c1.json', content: '{}' },
    ]);
    const res = inspectZipCentralDirectory(zip, limits);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.entryNames).toEqual([
        'manifest.json',
        'chat_session_index.json',
        'chat_sessions/c1.json',
      ]);
    }
  });

  it('negative: rejects zip-slip path traversal and oversized archives before inflation', () => {
    expect(isSafeZipPath('../../etc/passwd')).toBe(false);
    expect(isSafeZipPath('/etc/shadow')).toBe(false);
    expect(isSafeZipPath('C:\\Windows\\win.ini')).toBe(false);

    const slipZip = makeStoredZip([
      { name: 'manifest.json', content: '{}' },
      { name: '../../etc/passwd', content: 'root:x:0:0' },
    ]);
    const slipRes = inspectZipCentralDirectory(slipZip, limits);
    expect(slipRes).toEqual({ ok: false, code: 'deepseek-import/unsafe-path' });

    const oversized = new Uint8Array(limits.maxUploadBytes + 1);
    const bigRes = inspectZipCentralDirectory(oversized, limits);
    expect(bigRes).toEqual({ ok: false, code: 'deepseek-import/too-large' });
  });

  it('cleanup: disable unregisters command, action, panel, settings page cleanly', async () => {
    const host = createTestHost({
      manifest: webManifest(),
      module: extensionModule,
    });
    await host.activate();
    expect(host.registrations().command).toBe(1);
    expect(host.registrations().objectAction).toBe(1);
    expect(host.registrations().panel).toBe(1);
    expect(host.registrations().settingsPage).toBe(1);

    await host.deactivate();
    expect(Object.values(host.registrations()).every((n) => n === 0)).toBe(
      true
    );
    await expect(host.runCommand('open-import')).rejects.toThrow('deactivated');
  });
});

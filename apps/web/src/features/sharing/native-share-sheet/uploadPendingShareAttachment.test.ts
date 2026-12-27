import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { uploadFile, makePresignedUrl, toastFailure } = vi.hoisted(() => ({
  uploadFile: vi.fn(),
  makePresignedUrl: vi.fn(),
  toastFailure: vi.fn(),
}));
vi.mock('@core/constant/allBlocks', () => ({
  fileTypeToBlockName: (type: string) => type,
}));
vi.mock('@core/util/upload', () => ({ uploadFile, chatRuleset: {} }));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: toastFailure },
}));

import { createInputAttachmentTracker } from '@channel/Input/attachment-tracker';
import { getNativeStagedUpload } from '@core/mobile/nativeStagedUpload';
import {
  observeTransfers,
  type TransferState,
  transferCounts,
} from '@core/util/rox-activity';
import type { PendingShareFile } from '@macro/tauri';
import { uploadPendingShareAttachment } from './uploadPendingShareAttachment';

const file: PendingShareFile = {
  token: 'share-stage-fixture',
  name: 'photo.png',
  mimeType: 'image/png',
  size: 32 * 1024 * 1024,
  sha256: 'ab'.repeat(32),
  previewSrc: 'asset://fixture',
};
beforeEach(() => {
  vi.resetAllMocks();
  vi.spyOn(console, 'error').mockImplementation(() => {});
  makePresignedUrl.mockResolvedValue({
    id: 'static-fixture',
    upload_url: 'https://example.com/upload',
  });
});
afterEach(() => vi.restoreAllMocks());

it('reports a failed native upload and can retry it without duplicate attachments', async () => {
  const tracker = createInputAttachmentTracker();
  const nativeUpload = vi
    .fn()
    .mockRejectedValueOnce(new Error('Offline'))
    .mockResolvedValueOnce(undefined);
  const options = {
    file,
    tracker,
    prepareMedia: makePresignedUrl,
    uploadPendingShareFile: nativeUpload,
    isActive: () => true,
  };
  expect(await uploadPendingShareAttachment(options)).toBe('failed');
  expect(tracker.attachments()).toEqual([]);
  expect(await uploadPendingShareAttachment(options)).toBe('uploaded');
  expect(tracker.attachments()).toEqual([
    expect.objectContaining({
      id: 'static-fixture',
      name: file.name,
      size: file.size,
    }),
  ]);
});

it('keeps the file pending until native bytes finish uploading', async () => {
  const tracker = createInputAttachmentTracker();
  let finish: (() => void) | undefined;
  const nativeUpload = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        finish = resolve;
      })
  );
  const result = uploadPendingShareAttachment({
    file,
    tracker,
    prepareMedia: makePresignedUrl,
    uploadPendingShareFile: nativeUpload,
    isActive: () => true,
  });
  await vi.waitFor(() => expect(nativeUpload).toHaveBeenCalledOnce());
  expect(tracker.hasPending()).toBe(true);
  finish?.();
  expect(await result).toBe('uploaded');
  expect(tracker.hasPending()).toBe(false);
});

it('preserves document staging metadata instead of uploading an empty placeholder', async () => {
  const tracker = createInputAttachmentTracker();
  uploadFile.mockResolvedValue({
    failed: false,
    destination: 'dss',
    type: 'document',
    documentId: 'doc-fixture',
    fileType: 'pdf',
  });
  expect(
    await uploadPendingShareAttachment({
      file: { ...file, name: 'manual.pdf', mimeType: 'application/pdf' },
      tracker,
      prepareMedia: makePresignedUrl,
      uploadPendingShareFile: vi.fn(),
      isActive: () => true,
    })
  ).toBe('uploaded');
  expect(uploadFile.mock.calls[0][2]).toMatchObject({
    transferOwner: 'caller',
  });
  const uploaded = uploadFile.mock.calls[0][0];
  expect(getNativeStagedUpload(uploaded)).toMatchObject({
    token: file.token,
    size: file.size,
    sha256: file.sha256,
  });
  expect(tracker.attachments()).toEqual([
    expect.objectContaining({
      id: 'doc-fixture',
      kind: 'document',
      size: file.size,
    }),
  ]);
});

it('skips an iOS document without a staged digest instead of failing the share', async () => {
  const tracker = createInputAttachmentTracker();
  expect(
    await uploadPendingShareAttachment({
      file: {
        ...file,
        name: 'manual.pdf',
        mimeType: 'application/pdf',
        sha256: undefined,
      },
      tracker,
      prepareMedia: makePresignedUrl,
      uploadPendingShareFile: vi.fn(),
      isActive: () => true,
    })
  ).toBe('skipped');
  expect(uploadFile).not.toHaveBeenCalled();
  expect(tracker.attachments()).toEqual([]);
  expect(toastFailure).toHaveBeenCalledWith(
    "Can't share manual.pdf from iOS yet"
  );
});

const documentShare = {
  ...file,
  name: 'brief.pdf',
  mimeType: 'application/pdf',
};
const documentResult = {
  failed: false,
  destination: 'dss',
  type: 'document',
  documentId: 'fixture-pdf',
  fileType: 'pdf',
};

it.each([file, documentShare])(
  'reports one transfer through attachment acceptance for $name',
  async (shared) => {
    const tracker = createInputAttachmentTracker();
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    uploadFile.mockResolvedValue(documentResult);
    const options = {
      file: shared,
      tracker,
      isActive: () => true,
      prepareMedia: makePresignedUrl,
      uploadPendingShareFile: async () => {},
    };
    try {
      const pending = uploadPendingShareAttachment(options);
      expect(transferCounts().uploads).toBe(1);
      expect(await pending).toBe('uploaded');
      expect(states).toEqual(['upload', 'success']);
      expect(transferCounts().uploads).toBe(0);
    } finally {
      stop();
    }
  }
);

it.each([file, documentShare])(
  'treats a discarded $name as neutral even on late failure',
  async (shared) => {
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    try {
      for (const reject of [false, true]) {
        const tracker = createInputAttachmentTracker();
        let active = true;
        const started = Promise.withResolvers<void>();
        const put = Promise.withResolvers<void>();
        uploadFile.mockImplementation(async () => {
          started.resolve();
          await put.promise;
          return documentResult;
        });
        const result = uploadPendingShareAttachment({
          file: shared,
          tracker,
          isActive: () => active,
          prepareMedia: makePresignedUrl,
          uploadPendingShareFile: () => {
            started.resolve();
            return put.promise;
          },
        });
        await started.promise;
        active = false;
        if (reject) put.reject(new Error('Discarded while uploading'));
        else put.resolve();
        expect(await result).toBe('skipped');
        expect(transferCounts().uploads).toBe(0);
        expect(tracker.attachments().some((item) => !item.pending)).toBe(false);
      }
      expect(states).toEqual(['upload', 'idle', 'upload', 'idle']);
    } finally {
      stop();
    }
  }
);

it.each([file, documentShare])(
  'reports a failed active transfer for $name',
  async (shared) => {
    const tracker = createInputAttachmentTracker();
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    uploadFile.mockResolvedValue({ failed: true, error: new Error('Offline') });
    try {
      expect(
        await uploadPendingShareAttachment({
          file: shared,
          tracker,
          isActive: () => true,
          prepareMedia: makePresignedUrl,
          uploadPendingShareFile: async () => {
            throw new Error('Offline');
          },
        })
      ).toBe('failed');
      expect(states).toEqual(['upload', 'error']);
      expect(tracker.attachments()).toEqual([]);
    } finally {
      stop();
    }
  }
);

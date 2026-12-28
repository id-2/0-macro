import {
  beginRoxTransfer,
  observeTransfers,
  type TransferState,
} from '@core/util/rox-activity';
import { afterEach, describe, expect, it } from 'vitest';
import {
  measuredUploadProgress,
  trackUpload,
  type UploadProgressHandle,
  uploadProgress,
} from './uploadProgress';

const handles: UploadProgressHandle[] = [];
function track(name: string, size: number) {
  const handle = trackUpload(name, size);
  handles.push(handle);
  return handle;
}

afterEach(() => {
  for (const handle of handles.splice(0)) handle.done();
});

describe('shared transfer status', () => {
  it('keeps an earlier transfer active across a view remount', () => {
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    const finish = beginRoxTransfer('upload');
    stop();
    states.length = 0;
    const detach = observeTransfers((state) => states.push(state));
    try {
      expect(states).toEqual(['upload']);
      const download = beginRoxTransfer('download');
      download('success');
      expect(states.at(-1)).toBe('upload');
      finish('error');
      expect(states.at(-1)).toBe('error');
    } finally {
      finish();
      detach();
    }
  });

  it('keeps concurrent work visible before reporting a partial failure', () => {
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    try {
      const upload = beginRoxTransfer('upload');
      const download = beginRoxTransfer('download');
      expect(states.at(-1)).toBe('download');
      download('error');
      expect(states.at(-1)).toBe('upload');
      upload('success');
      expect(states.at(-1)).toBe('error');
    } finally {
      stop();
    }
  });

  it('ignores stale completion after cancellation and a retry', () => {
    const states: TransferState[] = [];
    const stop = observeTransfers((state) => states.push(state));
    try {
      const original = beginRoxTransfer('upload');
      original('cancel');
      expect(states.at(-1)).toBe('idle');
      const retry = beginRoxTransfer('upload');
      original('error');
      expect(states.at(-1)).toBe('upload');
      retry('success');
      expect(states.at(-1)).toBe('success');
    } finally {
      stop();
    }
  });
});

describe('uploadProgress', () => {
  it('reports only known byte counts in start order and never rounds up to completion', () => {
    track('hashing', 100).preparing(0.4);
    track('indeterminate', 100).sending(null);
    track('empty', 0).sending(0);
    track('invalid', 10).sending(Number.NaN);
    track('negative', 10).sending(-1);
    track('overshoot', 10).sending(11);
    track('server', 100).processing(0.9);
    expect(measuredUploadProgress()).toEqual([]);
    const first = track('first', 1000);
    const second = track('second', 200);
    second.sending(0);
    first.sending(999);
    track('third', 100).sending(100);
    track('fourth', 300).sending(150);
    expect(measuredUploadProgress()).toEqual([99, 0, 100]);
    first.done();
    expect(measuredUploadProgress()).toEqual([0, 100, 50]);
  });

  it('is empty when nothing is uploading', () => {
    expect(uploadProgress()).toBeNull();
  });

  it('spins while preparing, then reports bytes sent', () => {
    const upload = track('Report', 200);
    expect(uploadProgress()).toEqual({
      label: 'Preparing Report',
      fraction: null,
    });

    upload.sending(50);
    expect(uploadProgress()).toEqual({
      label: 'Uploading Report',
      fraction: 0.25,
    });
  });

  it('reports how much of a folder has been read while preparing', () => {
    const upload = track('Archive', 0);
    upload.preparing(0.4);
    expect(uploadProgress()).toEqual({
      label: 'Preparing Archive',
      fraction: 0.4,
    });
  });

  it('spins while the server processes the sent file', () => {
    const upload = track('Report', 200);
    upload.sending(200);
    upload.processing();
    expect(uploadProgress()).toEqual({
      label: 'Processing Report',
      fraction: null,
    });
  });

  it('follows the server once it reports how much it has processed', () => {
    const upload = track('Archive', 200);
    upload.sending(200);
    upload.processing(null);
    upload.processing(0.75);
    expect(uploadProgress()).toEqual({
      label: 'Processing Archive',
      fraction: 0.75,
    });
  });

  it('spins when the transport cannot measure bytes', () => {
    track('Photo', 100).sending(null);
    expect(uploadProgress()?.fraction).toBeNull();
  });

  it('combines concurrent uploads by bytes', () => {
    const first = track('Report', 100);
    const second = track('Deck', 300);
    const third = track('Notes', 100);
    first.sending(100);
    first.processing();
    second.sending(150);

    expect(uploadProgress()).toEqual({
      label: 'Uploading 3 files',
      fraction: 0.5,
    });

    third.done();
    expect(uploadProgress()?.label).toBe('Uploading 2 files');
    expect(uploadProgress()?.fraction).toBe(250 / 400);
  });

  it('names the stage several uploads share', () => {
    const first = track('Archive', 100);
    const second = track('Scans', 100);
    first.sending(100);
    first.processing();
    second.sending(100);
    second.processing();

    expect(uploadProgress()?.label).toBe('Processing 2 files');
  });

  it('drops an upload once it is done', () => {
    const upload = track('Report', 100);
    upload.done();
    upload.done();
    expect(uploadProgress()).toBeNull();
  });

  it('never reports more than every byte', () => {
    track('Report', 100).sending(150);
    expect(uploadProgress()?.fraction).toBe(1);
  });
});

import type { NotionImportReport } from '@service-cognition/import';
import { describe, expect, it } from 'vitest';
import {
  applyMailImportReceipt,
  MAX_ARCHIVE_BYTES,
  MAX_EML_BYTES,
  MAX_EML_FILES,
  type MailImportJob,
  mailImportProgress,
  matchPendingMailFiles,
  validateMailFiles,
} from '../../mail-import/core/mail-import';
import { importJob, visibleImportRuns } from './import-job';

const NOW = Date.parse('2026-11-06T12:00:00Z');

const WRITING: NotionImportReport = {
  status: 'importing',
  onTeam: false,
  pages: 10,
  dataSources: 2,
  copy: 12,
  tasks: 0,
  skip: 0,
  hand: 0,
  documents: 10,
  databases: 2,
  databaseRows: 40,
  taskRows: 0,
  imported: 3,
  waiting: 7,
  writing: 1,
  waitingOnTeammates: 1,
};

describe('importJob', () => {
  it('follows a Notion run from scanning through writing to done', () => {
    const scanning = importJob(
      {
        source: 'notion',
        status: 'running',
        updated_at: '2026-11-06T11:59:00Z',
        scanned: { pages: 40, dataSources: 3 },
      },
      { report: undefined, slackChannelsImporting: 0 }
    );
    expect(scanning.phase).toEqual({ kind: 'scanning', found: 40 });
    expect(scanning.dismissable).toBe(false);
    expect(scanning.sessionId).toBeUndefined();

    const deciding = importJob(
      {
        source: 'notion',
        status: 'running',
        updated_at: '2026-11-06T11:59:30Z',
        review_session_id: 'session-1',
      },
      {
        report: { ...WRITING, status: 'running', deciding: 5 },
        slackChannelsImporting: 0,
      }
    );
    expect(deciding.phase).toEqual({ kind: 'deciding', remaining: 5 });
    expect(deciding.sessionId).toBe('session-1');

    const writing = importJob(
      {
        source: 'notion',
        status: 'importing',
        updated_at: '2026-11-06T11:59:50Z',
        review_session_id: 'session-1',
      },
      { report: WRITING, slackChannelsImporting: 0 }
    );
    expect(writing.phase).toEqual({ kind: 'importing', done: 3, total: 12 });

    const done = importJob(
      {
        source: 'notion',
        status: 'completed',
        updated_at: '2026-11-06T12:00:00Z',
        review_session_id: 'session-1',
      },
      { report: undefined, slackChannelsImporting: 0 }
    );
    expect(done.phase).toEqual({ kind: 'completed', outcome: { kind: 'all' } });
    expect(done.dismissable).toBe(true);
  });

  it('waits for approval once a tracker plan is ready', () => {
    const job = importJob(
      { source: 'linear', status: 'ready', updated_at: '2026-11-06T11:00:00Z' },
      { report: undefined, slackChannelsImporting: 0 }
    );
    expect(job.phase).toEqual({ kind: 'awaitingApproval' });
    expect(job.dismissable).toBe(true);
  });

  it('counts Slack channels being imported after discovery', () => {
    const job = importJob(
      { source: 'slack', status: 'ready', updated_at: '2026-11-01T11:00:00Z' },
      { report: undefined, slackChannelsImporting: 4 }
    );
    expect(job.phase).toEqual({ kind: 'importingChannels', channels: 4 });
    expect(job.dismissable).toBe(false);
  });

  it('says why a run failed, by its kind', () => {
    const failed = importJob(
      {
        source: 'notion',
        status: 'failed',
        updated_at: '2026-11-06T11:00:00Z',
        error: 'raw proxy detail',
        error_kind: 'access_lost',
      },
      { report: undefined, slackChannelsImporting: 0 }
    );
    expect(failed.phase).toEqual({ kind: 'failed', errorKind: 'access_lost' });

    const unexplained = importJob(
      { source: 'jira', status: 'failed', updated_at: '2026-11-06T11:00:00Z' },
      { report: undefined, slackChannelsImporting: 0 }
    );
    expect(unexplained.phase).toEqual({ kind: 'failed', errorKind: null });
  });
});

describe('visibleImportRuns', () => {
  it('keeps moving runs, and settled ones for an hour unless dismissed', () => {
    const visible = visibleImportRuns(
      [
        {
          source: 'jira',
          status: 'failed',
          updated_at: '2026-11-06T11:30:00Z',
        },
        {
          source: 'linear',
          status: 'completed',
          updated_at: '2026-11-06T10:30:00Z',
        },
        {
          source: 'notion',
          status: 'importing',
          updated_at: '2026-11-05T09:00:00Z',
        },
        {
          source: 'slack',
          status: 'dismissed',
          updated_at: '2026-11-06T11:50:00Z',
        },
      ],
      {
        now: NOW,
        dismissed: new Set(['slack:dismissed:2026-11-06T11:50:00Z']),
        slackChannelsImporting: 0,
      }
    );

    expect(visible.map((run) => run.source)).toEqual(['jira', 'notion']);
  });
});

describe('a finished import', () => {
  const finished = (report: NotionImportReport | undefined) =>
    importJob(
      {
        source: 'notion',
        status: 'completed',
        error:
          '2 objects could not be fully imported. See the report for details.',
        updated_at: '2026-11-06T12:00:00Z',
      },
      { report, slackChannelsImporting: 0 }
    ).phase;
  const failure = (title: string) => ({
    importId: title,
    title,
    kind: 'page' as const,
    reason: "Notion couldn't be reached.",
  });

  it('that wrote nothing says so', () => {
    expect(
      finished({
        ...WRITING,
        status: 'completed',
        imported: 0,
        failures: [failure('Roadmap'), failure('Spec')],
      })
    ).toEqual({ kind: 'completed', outcome: { kind: 'nothing' } });
  });

  it('that wrote some counts its problems', () => {
    expect(
      finished({
        ...WRITING,
        status: 'completed',
        imported: 3,
        failures: [failure('Roadmap'), failure('Spec')],
      })
    ).toEqual({ kind: 'completed', outcome: { kind: 'some', problems: 2 } });
  });

  it('whose failures are only a sample does not count them', () => {
    // The report lists at most 50 failures, so 50 may mean more.
    expect(
      finished({
        ...WRITING,
        status: 'completed',
        imported: 3,
        failures: Array.from({ length: 50 }, (_, index) =>
          failure(`Page ${index}`)
        ),
      })
    ).toEqual({ kind: 'completed', outcome: { kind: 'some', problems: null } });
  });

  it('with problems but no report yet does not count them', () => {
    expect(finished(undefined)).toEqual({
      kind: 'completed',
      outcome: { kind: 'some', problems: null },
    });
  });
});

describe('historical mail import planning', () => {
  it('rejects oversized selection before any file content is read', () => {
    expect(validateMailFiles([])).toBe('no-files');
    expect(validateMailFiles([{ name: 'archive.mbox', size: 12 }])).toBe(
      'invalid-files'
    );
    expect(
      validateMailFiles([{ name: 'message.EML', size: MAX_EML_BYTES }])
    ).toBeUndefined();
    expect(
      validateMailFiles([{ name: 'message.eml', size: MAX_EML_BYTES + 1 }])
    ).toBe('file-too-large');
    expect(
      validateMailFiles(
        Array.from({ length: MAX_EML_FILES + 1 }, () => ({
          name: 'a.eml',
          size: 1,
        }))
      )
    ).toBe('too-many-files');
    expect(
      validateMailFiles(
        Array.from({ length: MAX_ARCHIVE_BYTES / MAX_EML_BYTES + 1 }, () => ({
          name: 'a.eml',
          size: MAX_EML_BYTES,
        }))
      )
    ).toBe('archive-too-large');
  });

  it('rejects empty content and filenames the service cannot accept', () => {
    for (const file of [
      { name: 'empty.eml', size: 0 },
      { name: 'bad\u0001.eml', size: 1 },
      { name: 'bad\u0085.eml', size: 1 },
      { name: `${'a'.repeat(252)}.eml`, size: 1 },
      { name: `${'Ж'.repeat(126)}.eml`, size: 1 },
    ])
      expect(validateMailFiles([file])).toBe('invalid-files');
    expect(
      validateMailFiles([{ name: `${'a'.repeat(251)}.eml`, size: 1 }])
    ).toBeUndefined();
    expect(
      validateMailFiles([{ name: `${'Ж'.repeat(125)}.eml`, size: 1 }])
    ).toBeUndefined();
  });

  it('matches each pending occurrence once by both content hash and size', () => {
    const job: MailImportJob = {
      id: 'job',
      targetLinkId: 'archive',
      state: 'paused',
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      items: ['imported', 'failed', 'pending', 'pending'].map(
        (state, index) => ({
          key: `entry-${index}`,
          filename: 'same.eml',
          sha256: 'a'.repeat(64),
          size: 12,
          state: state as 'imported' | 'failed' | 'pending',
          deleted: index === 0,
          alreadyPresent: false,
        })
      ),
    };
    const file = {
      key: 'selected',
      filename: 'renamed.eml',
      sha256: 'a'.repeat(64),
      size: 12,
    };
    expect(matchPendingMailFiles(job, [file])).toEqual([
      { itemKey: 'entry-2', fileKey: 'selected' },
    ]);
    expect(matchPendingMailFiles(job, [{ ...file, size: 13 }])).toEqual([]);
    expect(
      matchPendingMailFiles(job, [{ ...file, sha256: 'b'.repeat(64) }])
    ).toEqual([]);
    expect(mailImportProgress(job)).toEqual({
      total: 4,
      imported: 1,
      failed: 1,
      alreadyPresent: 0,
      removed: 0,
      kept: 0,
      pending: 2,
      bytes: 48,
    });
  });

  it('applies a receipt only to its own occurrence of the opened job', () => {
    const job: MailImportJob = {
      id: 'job',
      targetLinkId: 'archive',
      state: 'running',
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      // Identical bytes keep separate occurrence keys.
      items: ['first', 'second'].map((key) => ({
        key,
        filename: 'same.eml',
        sha256: 'a'.repeat(64),
        size: 12,
        state: 'pending' as const,
        deleted: false,
        alreadyPresent: false,
      })),
    };
    const receipt = {
      jobId: 'job',
      targetLinkId: 'archive',
      state: 'running' as const,
      item: {
        ...job.items[1],
        state: 'imported' as const,
        threadId: 'thread',
      },
    };
    expect(applyMailImportReceipt(job, receipt)).toEqual({
      ...job,
      items: [job.items[0], receipt.item],
    });
    expect(
      applyMailImportReceipt(job, { ...receipt, state: 'completed' })?.state
    ).toBe('completed');
    for (const foreign of [
      { ...receipt, jobId: 'another-job' },
      { ...receipt, targetLinkId: 'another-inbox' },
      { ...receipt, item: { ...receipt.item, key: 'unknown' } },
      { ...receipt, item: { ...receipt.item, sha256: 'b'.repeat(64) } },
      { ...receipt, item: { ...receipt.item, size: 13 } },
      { ...receipt, item: { ...receipt.item, filename: 'other.eml' } },
    ])
      expect(applyMailImportReceipt(job, foreign)).toBeUndefined();
  });

  it('never lets a late receipt reopen a finished job or settled occurrence', () => {
    const imported = {
      key: 'first',
      filename: 'first.eml',
      sha256: 'a'.repeat(64),
      size: 12,
      state: 'imported' as const,
      threadId: 'thread',
      deleted: true,
      alreadyPresent: false,
    };
    const job: MailImportJob = {
      id: 'job',
      targetLinkId: 'archive',
      state: 'completed',
      createdAt: '2026-12-14T12:00:00Z',
      fallbackReceivedAt: '2026-12-14T12:00:00Z',
      items: [imported],
    };
    const late = applyMailImportReceipt(job, {
      jobId: 'job',
      targetLinkId: 'archive',
      state: 'running',
      item: {
        ...imported,
        state: 'pending',
        threadId: undefined,
        deleted: false,
      },
    });
    expect(late).toEqual(job);
    expect(
      applyMailImportReceipt(job, {
        jobId: 'job',
        targetLinkId: 'archive',
        state: 'running',
        item: { ...imported, deleted: false },
      })?.items[0].deleted
    ).toBe(true);
  });
});

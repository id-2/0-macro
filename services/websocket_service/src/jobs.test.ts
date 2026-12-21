import { describe, expect, test } from 'bun:test';
import { createJobs } from './jobs';

function client() {
  const sent: Record<string, unknown>[] = [];
  return { sent, send: (message: string) => sent.push(JSON.parse(message)) };
}

const request = JSON.stringify({ requestId: 'r1', action: 'docx_upload' });

describe('word upload jobs', () => {
  test('a request gets a job id at once and its result later', () => {
    const jobs = createJobs(() => 'job-1');
    const browser = client();

    expect(jobs.submit(browser, request)).toBe(true);
    expect(browser.sent[0]).toEqual({
      jobId: 'job-1',
      macroRequestId: 'r1',
      event: 'docx_upload',
      status: 'Success',
      data: { error: false, data: { success: true } },
    });

    const data = { error: false, data: { converted: true, bomParts: [] } };
    const result = JSON.stringify({ jobId: 'job-1', status: 'Completed', data });
    expect(jobs.finish(result)).toBe(true);
    expect(browser.sent[1]).toMatchObject({ macroRequestId: 'r1', data });
    expect(jobs.finish(result)).toBe(false);
  });

  test('other messages start nothing', () => {
    const jobs = createJobs();
    const browser = client();
    for (const message of ['{"action":"wsping"}', 'ping', 'null', '{}']) {
      expect(jobs.submit(browser, message)).toBe(false);
    }
    expect(browser.sent).toEqual([]);
  });

  test('a browser that left hears nothing', () => {
    const jobs = createJobs(() => 'job-1');
    const browser = client();
    jobs.submit(browser, request);
    jobs.drop(browser);
    expect(jobs.finish('{"jobId":"job-1"}')).toBe(false);
    expect(browser.sent).toHaveLength(1);
  });
});

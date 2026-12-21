import { describe, expect, spyOn, test } from 'bun:test';
import { createJobs } from './jobs';

function client() {
  const sent: Record<string, unknown>[] = [];
  return { sent, send: (message: string) => sent.push(JSON.parse(message)) };
}

function setup() {
  const saved: string[][] = [];
  const jobs = createJobs({
    newId: () => 'job-1',
    save: async (...job) => saved.push(job),
  });
  return { jobs, saved, browser: client() };
}

const request = JSON.stringify({ requestId: 'r1', action: 'docx_upload' });

describe('word upload jobs', () => {
  test('a request is recorded, gets a job id, and its result later', async () => {
    const { jobs, saved, browser } = setup();

    expect(await jobs.submit(browser, request)).toBe(true);
    expect(saved).toEqual([['job-1', 'docx_upload']]);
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

  test('a job that could not be recorded is refused', async () => {
    const log = spyOn(console, 'error').mockImplementation(() => {});
    const jobs = createJobs({ save: () => Promise.reject(new Error('down')) });
    const browser = client();
    expect(await jobs.submit(browser, request)).toBe(true);
    expect(browser.sent).toEqual([
      {
        macroRequestId: 'r1',
        status: 'Error',
        error: 'Could not start the upload',
      },
    ]);
    log.mockRestore();
  });

  test('other messages start nothing', async () => {
    const { jobs, saved, browser } = setup();
    for (const message of ['{"action":"wsping"}', 'ping', 'null', '{}']) {
      expect(await jobs.submit(browser, message)).toBe(false);
    }
    expect(browser.sent).toEqual([]);
    expect(saved).toEqual([]);
  });

  test('a browser that left hears nothing', async () => {
    const { jobs, browser } = setup();
    await jobs.submit(browser, request);
    jobs.drop(browser);
    expect(jobs.finish('{"jobId":"job-1"}')).toBe(false);
    expect(browser.sent).toHaveLength(1);
  });
});

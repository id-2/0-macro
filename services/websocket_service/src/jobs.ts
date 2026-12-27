/**
 * Word upload jobs: the browser asks for one over its websocket, uploads the
 * document under its id, and hears back when the document is converted.
 * In production a Lambda delivers that news; here the converter's Lambda
 * client is pointed at this service instead (`LOCAL_LAMBDA_URL`).
 */

/** The part of a websocket a job needs. */
export type Client = { send(message: string): unknown };

type Job = { client: Client; requestId: string; startedAt: number };

const JOB_TYPE = 'docx_upload';
/** The proxy lets anyone connect, so open jobs are bounded and expire. */
export const MAX_OPEN_PER_CLIENT = 50;
export const MAX_OPEN = 2_000;
export const JOB_LIFETIME_MS = 15 * 60 * 1000;

function parse(text: string): Record<string, unknown> | undefined {
  try {
    const value: unknown = JSON.parse(text);
    return typeof value === 'object' && value !== null
      ? (value as Record<string, unknown>)
      : undefined;
  } catch {
    return undefined;
  }
}

export function createJobs(options: {
  /** Records the job, so document storage can attach the document to it. */
  save: (jobId: string, jobType: string) => Promise<unknown>;
  newId?: () => string;
  now?: () => number;
}) {
  const newId = options.newId ?? (() => crypto.randomUUID());
  const now = options.now ?? Date.now;
  const jobs = new Map<string, Job>();

  const answer = (jobId: string, job: Job, data: unknown) =>
    job.client.send(
      JSON.stringify({
        jobId,
        macroRequestId: job.requestId,
        event: JOB_TYPE,
        status: 'Success',
        data,
      })
    );

  const refuse = (client: Client, requestId: string) =>
    client.send(
      JSON.stringify({
        macroRequestId: requestId,
        status: 'Error',
        error: 'Could not start the upload',
      })
    );

  /** Whether one more job fits, after forgetting the ones nobody finished. */
  const hasRoom = (client: Client) => {
    let own = 0;
    for (const [jobId, job] of jobs) {
      if (now() - job.startedAt > JOB_LIFETIME_MS) jobs.delete(jobId);
      else if (job.client === client) own++;
    }
    return own < MAX_OPEN_PER_CLIENT && jobs.size < MAX_OPEN;
  };

  return {
    /** Starts the job a message asks for. Resolves to whether it asked for one. */
    async submit(client: Client, message: string): Promise<boolean> {
      const request = parse(message);
      if (
        request?.action !== JOB_TYPE ||
        typeof request.requestId !== 'string'
      ) {
        return false;
      }
      const { requestId } = request;
      if (!hasRoom(client)) {
        refuse(client, requestId);
        return true;
      }
      const jobId = newId();
      const job = { client, requestId, startedAt: now() };
      jobs.set(jobId, job);
      try {
        await options.save(jobId, JOB_TYPE);
      } catch (error) {
        console.error('Could not record an upload job', error);
        jobs.delete(jobId);
        refuse(client, requestId);
        return true;
      }
      // The browser may have left while the job was being recorded.
      if (!jobs.has(jobId)) return true;
      answer(jobId, job, { error: false, data: { success: true } });
      return true;
    },

    /** Passes a finished job's result on. Returns whether the job is known. */
    finish(body: string): boolean {
      const result = parse(body);
      const jobId = result?.jobId;
      if (typeof jobId !== 'string') return false;
      const job = jobs.get(jobId);
      if (!job) return false;
      jobs.delete(jobId);
      answer(jobId, job, result?.data);
      return true;
    },

    /** Forgets the jobs of a browser that left. */
    drop(client: Client) {
      for (const [jobId, job] of jobs) {
        if (job.client === client) jobs.delete(jobId);
      }
    },
  };
}

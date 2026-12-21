/**
 * Word upload jobs: the browser asks for one over its websocket, uploads the
 * document under its id, and hears back when the document is converted.
 * In production a Lambda delivers that news; here the converter's Lambda
 * client is pointed at this service instead (`LOCAL_LAMBDA_URL`).
 */

/** The part of a websocket a job needs. */
export type Client = { send(message: string): unknown };

type Job = { client: Client; requestId: string };

const JOB_TYPE = 'docx_upload';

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
}) {
  const newId = options.newId ?? (() => crypto.randomUUID());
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
      const jobId = newId();
      const job = { client, requestId: request.requestId };
      try {
        await options.save(jobId, JOB_TYPE);
      } catch (error) {
        console.error('Could not record an upload job', error);
        client.send(
          JSON.stringify({
            macroRequestId: job.requestId,
            status: 'Error',
            error: 'Could not start the upload',
          })
        );
        return true;
      }
      jobs.set(jobId, job);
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

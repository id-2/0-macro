import { sql } from 'bun';
import { createJobs } from './jobs';

// The connection comes from DATABASE_URL.
const jobs = createJobs({
  save: (jobId, jobType) =>
    sql`INSERT INTO "UploadJob" ("jobId", "jobType") VALUES (${jobId}, ${jobType})`,
});

// A job no document was attached to is of no use after its upload.
const purge = () =>
  sql`DELETE FROM "UploadJob" WHERE "documentId" IS NULL AND "createdAt" < now() - interval '1 day'`.catch(
    (error: unknown) => console.error('Could not purge upload jobs', error)
  );
setInterval(purge, 60 * 60 * 1000);

const server = Bun.serve({
  port: 6969,
  fetch(req, server) {
    if (server.upgrade(req)) {
      return;
    }
    return new Response("WebSocket server running on port 6969", { status: 200 });
  },
  websocket: {
    open() {
      console.log("Client connected");
    },
    async message(ws, message) {
      if (!(await jobs.submit(ws, message.toString()))) {
        // The app reads this answer as a live connection.
        ws.send("pong");
      }
    },
    close(ws) {
      jobs.drop(ws);
      console.log("Client disconnected");
    },
  },
});

// Takes job results in place of the Lambda that delivers them in production.
// A port of its own, so the public proxy never reaches it.
const results = Bun.serve({
  port: 6970,
  routes: {
    "/2015-03-31/functions/:name/invocations": {
      async POST(req) {
        const known = jobs.finish(await req.text());
        console.log(known ? "Job result delivered" : "Job result had no listener");
        return new Response(null, { status: 202 });
      },
    },
  },
  fetch: () => new Response(null, { status: 404 }),
});

console.log(`WebSocket server listening on ws://localhost:${server.port}`);
console.log(`Job results accepted on port ${results.port}`);

import { createJobs } from './jobs';

const jobs = createJobs();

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
    message(ws, message) {
      if (!jobs.submit(ws, message.toString())) ws.send("ping");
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

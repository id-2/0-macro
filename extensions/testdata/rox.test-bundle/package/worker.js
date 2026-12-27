// Worker of the signed test bundle. The server serves this file as data, so the
// app build contains neither it nor its manifest. It speaks the sandbox
// protocol by hand because nothing bundles it.
const CHANNEL = 'rox.extension-sandbox.v1';
const PROTOCOL_VERSION = 1;

const pendingCalls = new Map();
/** Commands the host still waits for. */
const runningCommands = new Set();
let callSeq = 0;
let pings = 0;

function send(message) {
  self.postMessage({ channel: CHANNEL, ...message });
}

function callHost(target, method, args) {
  callSeq += 1;
  const callId = `call-${callSeq}`;
  return new Promise((resolve, reject) => {
    pendingCalls.set(callId, { resolve, reject });
    send({ kind: 'hostCall', callId, target, method, args });
  });
}

async function runBundlePing(requestId) {
  const tasks = await callHost('data', 'tasks.list', [{ limit: 1 }]);
  // The host gave up on this command, so it must not report success.
  if (!runningCommands.has(requestId)) return;
  pings += 1;
  const count = Array.isArray(tasks) ? tasks.length : 0;
  await callHost('ui', 'toast', [
    'toast_ping_done',
    { marker: `bundle-${pings}`, count },
  ]);
}

async function respond(requestId, run) {
  try {
    await run();
    send({ kind: 'response', requestId, ok: true });
  } catch (error) {
    send({
      kind: 'response',
      requestId,
      ok: false,
      error: {
        code: error?.code ?? 'handler_error',
        message: error?.message ?? 'Test bundle request failed',
      },
    });
  }
}

self.addEventListener('message', (event) => {
  const message = event.data;
  if (message?.channel !== CHANNEL) return;
  switch (message.kind) {
    case 'init':
      send({
        kind: 'initResult',
        requestId: message.requestId,
        protocolVersion: PROTOCOL_VERSION,
        handlerNames: ['runBundlePing'],
        transformNames: [],
        viewActionNames: [],
        hasActivate: false,
        hasDeactivate: false,
        hasDiagnose: false,
      });
      return;
    case 'activate':
    case 'deactivate':
      respond(message.requestId, async () => {});
      return;
    case 'runCommand':
      respond(message.requestId, async () => {
        if (message.handlerName !== 'runBundlePing') {
          throw Object.assign(new Error('Unknown command'), {
            code: 'not_found',
          });
        }
        runningCommands.add(message.requestId);
        try {
          await runBundlePing(message.requestId);
        } finally {
          runningCommands.delete(message.requestId);
        }
      });
      return;
    case 'abortCall':
      runningCommands.delete(message.targetRequestId);
      return;
    case 'hostCallResult': {
      const pending = pendingCalls.get(message.callId);
      if (!pending) return;
      pendingCalls.delete(message.callId);
      if (message.ok) {
        pending.resolve(message.value);
      } else {
        pending.reject(
          Object.assign(new Error(message.error.message), {
            code: message.error.code,
          }),
        );
      }
    }
  }
});

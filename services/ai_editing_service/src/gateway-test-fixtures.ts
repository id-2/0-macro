import { createServer, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';

/** What the fake gateway answers one model call with. */
export type Reply =
  | { tool: string; input: unknown }
  | { text: string }
  | { status: number; body: unknown; headers?: Record<string, string> }
  /** Never answers; `afterText` first starts a stream and then goes quiet. */
  | { hang: true; afterText?: string };

export type GatewayRequest = {
  path: string;
  authorization: string | undefined;
  body: {
    model: string;
    stream?: boolean;
    max_tokens?: number;
    max_completion_tokens?: number;
    tool_choice?: unknown;
    tools?: { function: { name: string } }[];
    messages: { role: string; content: unknown }[];
  };
};

/** A local stand-in for the gateway's Chat Completions API, over real HTTP. */
export async function fakeGateway() {
  const requests: GatewayRequest[] = [];
  let respond: (request: GatewayRequest, index: number) => Reply = () => {
    throw new Error('no reply set');
  };
  const server = createServer(async (req, res) => {
    let raw = '';
    for await (const chunk of req) raw += chunk;
    const request: GatewayRequest = {
      path: req.url!,
      authorization: req.headers.authorization,
      body: JSON.parse(raw || '{}'),
    };
    requests.push(request);
    send(res, request, respond(request, requests.length - 1));
  });
  await new Promise<void>((resolve) =>
    server.listen(0, '127.0.0.1', () => resolve())
  );
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}/v1`,
    requests,
    /** Set the answers and forget earlier requests. */
    reply: (next: typeof respond) => {
      respond = next;
      requests.length = 0;
    },
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

const usage = { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 };

function send(
  res: ServerResponse,
  { body: { stream, model } }: GatewayRequest,
  reply: Reply
) {
  const json = { 'content-type': 'application/json' };
  if ('status' in reply) {
    res.writeHead(reply.status, { ...json, ...reply.headers });
    res.end(JSON.stringify(reply.body));
    return;
  }
  const base = { id: 'chatcmpl-1', created: 1, model };
  const chunk = (delta: unknown, finish_reason: string | null = null) =>
    `data: ${JSON.stringify({
      ...base,
      object: 'chat.completion.chunk',
      choices: [{ index: 0, delta, finish_reason }],
    })}\n\n`;
  if ('hang' in reply) {
    if (reply.afterText !== undefined) {
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      res.write(chunk({ role: 'assistant', content: reply.afterText }));
    }
    return;
  }
  const isTool = 'tool' in reply;
  const finish = isTool ? 'tool_calls' : 'stop';
  const args = isTool ? JSON.stringify(reply.input) : '';
  const call = (extra: object) => ({
    id: `call-${crypto.randomUUID()}`,
    type: 'function',
    ...extra,
  });
  if (!stream) {
    res.writeHead(200, json);
    res.end(
      JSON.stringify({
        ...base,
        object: 'chat.completion',
        choices: [
          {
            index: 0,
            finish_reason: finish,
            message: isTool
              ? {
                  role: 'assistant',
                  content: null,
                  tool_calls: [
                    call({ function: { name: reply.tool, arguments: args } }),
                  ],
                }
              : { role: 'assistant', content: reply.text },
          },
        ],
        usage,
      })
    );
    return;
  }
  res.writeHead(200, { 'content-type': 'text/event-stream' });
  if (isTool) {
    // Arguments arrive in pieces, as they do from a real model.
    const middle = Math.floor(args.length / 2);
    const first = call({
      index: 0,
      function: { name: reply.tool, arguments: args.slice(0, middle) },
    });
    const rest = { index: 0, function: { arguments: args.slice(middle) } };
    res.write(chunk({ role: 'assistant', tool_calls: [first] }));
    res.write(chunk({ tool_calls: [rest] }));
  } else {
    for (const word of reply.text.split(/(?<= )/))
      res.write(chunk({ content: word }));
  }
  res.write(chunk({}, finish));
  res.write(`data: ${JSON.stringify({ ...base, choices: [], usage })}\n\n`);
  res.end('data: [DONE]\n\n');
}

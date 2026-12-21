import { createServer, type IncomingHttpHeaders, request } from 'node:http';
import { connect, type Socket } from 'node:net';
import type {
  Browser,
  BrowserContextOptions,
  WebSocketRoute,
} from '@playwright/test';
import { stackUrl } from './stack';

function localOrigin(value: string): URL {
  const url = new URL(value);
  if (
    !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname) ||
    !['http:', 'https:'].includes(url.protocol) ||
    !url.port ||
    url.username ||
    url.password ||
    url.pathname !== '/' ||
    url.search ||
    url.hash
  ) {
    throw new Error(
      'Document proof requires exact HTTP(S) loopback origins with explicit ports.'
    );
  }
  return url;
}

export function documentProofOrigins() {
  if (
    process.env.ROX_DOC_COLLAB_E2E !== '1' ||
    process.env.CHANNELS_E2E_PEOPLE !== undefined
  ) {
    throw new Error(
      'Set ROX_DOC_COLLAB_E2E=1 and use the stock synthetic accounts.'
    );
  }
  return [
    localOrigin(stackUrl()),
    ...(process.env.ROX_DOC_COLLAB_SERVICE_ORIGINS ?? '')
      .split(',')
      .map((origin) => origin.trim())
      .filter(Boolean)
      .map(localOrigin),
  ];
}

function dialHost(url: URL) {
  if (url.hostname === '[::1]') return '::1';
  return url.hostname === 'localhost' ? '127.0.0.1' : url.hostname;
}

/** Chromium follows redirect chains outside route handlers. Constrain its actual
 * connections too, including those to otherwise implicitly bypassed loopback ports. */
export async function startDocumentProxy(origins: readonly URL[]) {
  const allowed = new Map(origins.map((url) => [url.origin, url]));
  const sockets = new Set<Socket>();
  const server = createServer((incoming, outgoing) => {
    const url = URL.parse(incoming.url ?? '');
    const target = url && allowed.get(url.origin);
    if (
      !target ||
      target.protocol !== 'http:' ||
      url.username ||
      url.password
    ) {
      outgoing.writeHead(403).end();
      return;
    }
    const headers: IncomingHttpHeaders = {
      ...incoming.headers,
      host: target.host,
    };
    delete headers['proxy-connection'];
    const upstream = request(
      {
        hostname: dialHost(target),
        port: target.port,
        path: `${url.pathname}${url.search}`,
        method: incoming.method,
        headers,
      },
      (response) => {
        outgoing.writeHead(response.statusCode ?? 502, response.headers);
        response.pipe(outgoing);
      }
    );
    upstream.on('error', () => outgoing.destroy());
    outgoing.on('close', () => upstream.destroy());
    incoming.pipe(upstream);
  });
  server.on('connection', (socket) => {
    sockets.add(socket);
    socket.once('close', () => sockets.delete(socket));
  });
  server.on('connect', (incoming, downstream, head) => {
    const targets = origins.filter((url) => url.host === incoming.url);
    if (targets.length === 0) {
      downstream.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n');
      return;
    }
    // Chromium tunnels TLS and WebSockets via CONNECT. Wait for the first
    // browser bytes before dialing so the same host:port cannot change scheme.
    const tunnel = (first: Buffer) => {
      const protocol = first[0] === 0x16 ? 'https:' : 'http:';
      const target = targets.find((url) => url.protocol === protocol);
      if (!target) {
        downstream.destroy();
        return;
      }
      downstream.pause();
      const upstream = connect(Number(target.port), dialHost(target), () => {
        upstream.write(first);
        downstream.pipe(upstream).pipe(downstream);
      });
      upstream.on('error', () => downstream.destroy());
      downstream.on('close', () => upstream.destroy());
    };
    downstream.on('error', () => downstream.destroy());
    downstream.write('HTTP/1.1 200 Connection Established\r\n\r\n');
    if (head.length) tunnel(head);
    else downstream.once('data', tunnel);
  });
  const ready = Promise.withResolvers<void>();
  server.once('error', ready.reject);
  server.listen(0, '127.0.0.1', ready.resolve);
  await ready.promise;
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('No proxy port');
  return {
    server: `http://127.0.0.1:${address.port}`,
    bypass: '<-loopback>',
    close() {
      for (const socket of sockets) socket.destroy();
      server.close();
    },
  };
}

export async function openDocumentContext(
  browser: Browser,
  origins: readonly URL[],
  proxy: { server: string; bypass: string },
  options: Pick<BrowserContextOptions, 'storageState' | 'viewport'> = {},
  intercept?: (socket: WebSocketRoute, url: URL) => void | Promise<void>
) {
  const allowed = new Set(origins.map((url) => url.origin));
  const context = await browser.newContext({
    ...options,
    proxy: { server: proxy.server, bypass: proxy.bypass },
    ignoreHTTPSErrors: true,
    serviceWorkers: 'block',
  });
  await context.route('**/*', (route) => {
    const url = new URL(route.request().url());
    return allowed.has(url.origin) ? route.continue() : route.abort();
  });
  await context.routeWebSocket('**/*', (socket) => {
    const url = new URL(socket.url());
    const protocol = url.protocol === 'wss:' ? 'https:' : 'http:';
    if (!allowed.has(`${protocol}//${url.host}`)) return socket.close();
    if (intercept) return intercept(socket, url);
    socket.connectToServer();
  });
  return context;
}

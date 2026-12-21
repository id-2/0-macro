import { createServer, type Server } from 'node:http';
import { expect, test } from '@playwright/test';
import {
  documentProofOrigins,
  openDocumentContext,
  startDocumentProxy,
} from './harness/document-network';

test('document proof refuses an explicitly empty account override', () => {
  const env = {
    ROX_DOC_COLLAB_E2E: '1',
    CHANNELS_E2E_STACK_URL: 'https://localhost:24443',
    CHANNELS_E2E_PEOPLE: '',
    ROX_DOC_COLLAB_SERVICE_ORIGINS: '',
  };
  const previous = Object.keys(env).map(
    (key) => [key, process.env[key]] as const
  );
  Object.assign(process.env, env);
  try {
    expect(documentProofOrigins).toThrow('use the stock synthetic accounts');
  } finally {
    for (const [key, value] of previous) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  }
});

async function listen(server: Server) {
  const ready = Promise.withResolvers<void>();
  server.once('error', ready.reject);
  server.listen(0, '127.0.0.1', ready.resolve);
  await ready.promise;
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('No test port');
  return new URL(`http://127.0.0.1:${address.port}`);
}

test('document browser allows configured loopback and never reaches an unlisted port', async ({
  browser,
}) => {
  let rejectedRequests = 0;
  const denied = createServer((_request, response) => {
    rejectedRequests += 1;
    response.writeHead(200).end('wrong server');
  });
  denied.on('upgrade', (_request, socket) => {
    rejectedRequests += 1;
    socket.end('HTTP/1.1 426 Upgrade Required\r\n\r\n');
  });
  const blocked = await listen(denied);
  let allowedUpgrades = 0;
  let unexpectedProtocol = 0;
  const allowed = createServer((request, response) => {
    if (request.url === '/stay-local') {
      response.writeHead(302, { location: '/ready' }).end();
    } else if (request.url === '/leave-local') {
      response.writeHead(302, { location: `${blocked.origin}/blocked` }).end();
    } else if (request.url === '/wrong-protocol') {
      response
        .writeHead(302, { location: `https://${origin.host}/wrong` })
        .end();
    } else {
      response.writeHead(200).end('only the configured server');
    }
  });
  allowed.on('clientError', (_error, socket) => {
    unexpectedProtocol += 1;
    socket.destroy();
  });
  allowed.on('upgrade', (_request, socket) => {
    allowedUpgrades += 1;
    socket.end('HTTP/1.1 426 Upgrade Required\r\n\r\n');
  });
  const origin = await listen(allowed);
  const proxy = await startDocumentProxy([origin]);
  try {
    const context = await openDocumentContext(browser, [origin], proxy);
    try {
      const page = await context.newPage();
      await page.goto(`${origin.origin}/stay-local`);
      await expect(page).toHaveURL(`${origin.origin}/ready`);
      await expect(page.getByText('only the configured server')).toBeVisible();
      for (const path of [blocked.href, '/leave-local', '/wrong-protocol']) {
        const fetched = await page.evaluate(async (url) => {
          try {
            return (await fetch(url)).ok;
          } catch {
            return false;
          }
        }, path);
        expect(fetched).toBe(false);
      }
      expect(rejectedRequests).toBe(0);
      for (const url of [origin, blocked]) {
        await page.evaluate((address) => {
          const closed = Promise.withResolvers<void>();
          const socket = new WebSocket(address);
          socket.addEventListener('close', () => closed.resolve(), {
            once: true,
          });
          return closed.promise;
        }, `ws://${url.host}/connection`);
      }
      expect(allowedUpgrades).toBe(1);
      expect(rejectedRequests).toBe(0);
      expect(unexpectedProtocol).toBe(0);
    } finally {
      await context.close();
    }
  } finally {
    proxy.close();
    allowed.close();
    denied.close();
  }
});

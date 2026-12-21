import { execFileSync } from 'node:child_process';
import {
  type BrowserContext,
  expect,
  type Page,
  test,
  type WebSocketRoute,
} from '@playwright/test';
import { createDocument } from '../e2e/helpers/local-app';
import {
  documentProofOrigins,
  openDocumentContext,
  startDocumentProxy,
} from './harness/document-network';
import { firstCast, signInDocumentPeople } from './harness/people';

// Select --project=document-collaboration in document.playwright.config.ts.
// Set ROX_DOC_COLLAB_E2E=1 and CHANNELS_E2E_STACK_URL to the isolated seeded
// stack's proxy origin. Explicit comma-separated extra loopback origins can
// be supplied as ROX_DOC_COLLAB_SERVICE_ORIGINS when services use other ports.
// This exercise disconnects BEFORE the offline edit. It does not prove a lost
// acknowledgement after the server has already applied an update, nor History
// recovery, block moves, shared fields, or the linked-document view matrix.
function documentEditor(page: Page) {
  return page.getByRole('textbox', { name: 'Document content', exact: true });
}

async function appendToParagraph(page: Page, paragraph: string, text: string) {
  const editor = documentEditor(page);
  await editor.getByText(paragraph, { exact: true }).click();
  await editor.press('End');
  await page.keyboard.insertText(text);
}

test('DOC-01 real document replicas keep distinct edits after reconnect and a clean reopen', async ({
  browser,
}, testInfo) => {
  const origins = documentProofOrigins();
  const origin = origins[0];
  if (!origin) throw new Error('Missing isolated stack origin');
  const [owner, member] = await signInDocumentPeople(firstCast());
  expect(owner.person.email).toMatch(/@channels-e2e\.seed\.macro\.local$/);
  expect(member.person.email).toMatch(/@channels-e2e\.seed\.macro\.local$/);
  expect(owner.person.userId).not.toBe(member.person.userId);

  const proxy = await startDocumentProxy(origins);
  const contexts: BrowserContext[] = [];
  const evidence = {
    checkoutSha: execFileSync('git', ['rev-parse', 'HEAD'], {
      encoding: 'utf8',
    }).trim(),
    transports: new Set<string>(),
    connections: 0,
    sentFrames: 0,
    receivedFrames: 0,
    stages: [] as string[],
  };
  try {
    const ownerContext = await openDocumentContext(browser, origins, proxy, {
      storageState: owner.state,
      viewport: { width: 1440, height: 900 },
    });
    contexts.push(ownerContext);
    const page = await ownerContext.newPage();
    const ownerAPI = page.request;
    await page.goto(new URL('/app/component/unified-list', origin).href);
    const id = await createDocument(page);
    const documentPath = new URL(`/dss/documents/${id}`, origin).href;
    try {
      const docURL = new URL(`/app/md/${id}`, origin).href;
      const grantPath = new URL(
        `/dss/entities/document/${id}/direct-access/${encodeURIComponent(member.person.userId)}`,
        origin
      ).href;
      async function grant(accessLevel: 'edit' | 'view') {
        const response = await ownerAPI.put(grantPath, {
          data: { accessLevel },
          maxRedirects: 0,
        });
        expect(response.ok()).toBe(true);
      }
      const markdownPath = `${documentPath}/markdown`;
      async function readMarkdown(api = ownerAPI) {
        const response = await api.get(markdownPath, { maxRedirects: 0 });
        expect(response.status()).toBe(200);
        return (await response.json()) as {
          markdown: string;
          revision: string;
        };
      }
      async function expectMarkdown(paragraphs: readonly string[]) {
        await expect
          .poll(async () => (await readMarkdown()).markdown.trim())
          .toBe(paragraphs.join('\n\n'));
      }
      const initial = ['Synthetic left', 'Synthetic right'] as const;
      const merged = [
        'Synthetic left offline',
        'Synthetic right online',
      ] as const;
      const editor = documentEditor(page);
      await expect(editor).toBeEditable();
      await editor.fill(initial[0]);
      await editor.press('End');
      await editor.press('Enter');
      await page.keyboard.insertText(initial[1]);
      await expectMarkdown(initial);
      await grant('edit');

      const transport: { socket?: WebSocketRoute; partitioned: boolean } = {
        partitioned: false,
      };
      const collaboratorContext = await openDocumentContext(
        browser,
        origins,
        proxy,
        { storageState: member.state, viewport: { width: 390, height: 844 } },
        async (socket, url) => {
          const direct =
            url.pathname === `/sync/${id}/connect` ||
            url.pathname === `/${id}/connect`;
          if (
            !direct &&
            url.pathname !== '/dss/sync/ws' &&
            url.pathname !== '/sync/ws'
          ) {
            socket.connectToServer();
            return;
          }
          if (transport.partitioned) {
            await socket.close();
            return;
          }
          const server = socket.connectToServer();
          socket.onMessage((message) => {
            evidence.sentFrames += 1;
            server.send(message);
          });
          server.onMessage((message) => {
            evidence.receivedFrames += 1;
            socket.send(message);
          });
          transport.socket = socket;
          evidence.connections += 1;
          evidence.transports.add(direct ? 'direct' : 'gateway');
        }
      );
      contexts.push(collaboratorContext);
      const collaborator = await collaboratorContext.newPage();
      const collaboratorAPI = collaborator.request;
      await collaborator.goto(docURL);
      const remoteEditor = documentEditor(collaborator);
      await expect(remoteEditor).toBeEditable();
      await expect(remoteEditor.locator('p')).toHaveText(initial);
      await expect.poll(() => evidence.receivedFrames).toBeGreaterThan(0);
      evidence.stages.push(
        'separate seeded identities opened the same document'
      );

      if (!transport.socket) {
        throw new Error('Document sync socket was not routed');
      }
      const beforeReconnect = evidence.connections;
      transport.partitioned = true;
      await transport.socket.close();
      await Promise.all([
        appendToParagraph(collaborator, initial[0], ' offline'),
        appendToParagraph(page, initial[1], ' online'),
      ]);
      await expect(
        remoteEditor.getByText(merged[0], { exact: true })
      ).toBeVisible();
      await expectMarkdown([initial[0], merged[1]]);
      evidence.stages.push(
        'server saw the online edit but not the partitioned edit'
      );

      transport.partitioned = false;
      await expect
        .poll(() => evidence.connections)
        .toBeGreaterThan(beforeReconnect);
      await expect(editor.locator('p')).toHaveText(merged);
      await expect(remoteEditor.locator('p')).toHaveText(merged);
      await expectMarkdown(merged);
      const cleanContext = await openDocumentContext(browser, origins, proxy, {
        storageState: member.state,
        viewport: { width: 390, height: 844 },
      });
      contexts.push(cleanContext);
      const cleanReplica = await cleanContext.newPage();
      await cleanReplica.goto(docURL);
      await expect(documentEditor(cleanReplica).locator('p')).toHaveText(
        merged
      );
      evidence.stages.push(
        'both editors, server Markdown and a clean browser profile converged once'
      );

      await grant('view');
      await collaborator.reload();
      await expect(remoteEditor.locator('p')).toHaveText(merged);
      await expect(remoteEditor).not.toBeEditable();
      const { revision } = await readMarkdown(collaboratorAPI);
      const forbidden = await collaboratorAPI.put(markdownPath, {
        maxRedirects: 0,
        data: {
          markdown: 'Synthetic forbidden write',
          expectedRevision: revision,
        },
      });
      expect(forbidden.status()).toBe(403);
      expect((await readMarkdown()).markdown.trim()).toBe(merged.join('\n\n'));
      evidence.stages.push(
        'write access revoked: read-only reopen and server denied a current-revision write'
      );
    } finally {
      const deleted = await ownerAPI.delete(documentPath, { maxRedirects: 0 });
      expect(deleted.ok()).toBe(true);
    }
  } finally {
    try {
      await Promise.all(contexts.map((context) => context.close()));
    } finally {
      proxy.close();
      await testInfo.attach('document-collaboration-evidence', {
        body: JSON.stringify(
          { ...evidence, transports: [...evidence.transports] },
          null,
          2
        ),
        contentType: 'application/json',
      });
    }
  }
});

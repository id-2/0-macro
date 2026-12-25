// The browser half of verify_browser_import.py, which starts the services and
// passes their addresses and synthetic users in PROOF.
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const { expect } = require('playwright/test');
const proof = JSON.parse(process.env.PROOF);
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const report = (check, details = {}) =>
  console.log(JSON.stringify({ check, passed: true, ...details }));

/** `attachment` bytes per message make sizes comparable between runs. */
function eml(index, run, attachmentBytes) {
  const attachment = Buffer.alloc(attachmentBytes, `${run}-${index}-`);
  const lines = attachment
    .toString('base64')
    .replace(/.{76}/g, (line) => `${line}\r\n`);
  const raw = Buffer.from(
    [
      'From: Synthetic Sender <sender@example.test>',
      'To: owner@example.test',
      `Subject: ${run} ${index}`,
      `Message-ID: <${run}-${index}@example.test>`,
      `Date: Mon, 01 Jan 2024 00:${String(index % 60).padStart(2, '0')}:00 +0000`,
      'MIME-Version: 1.0',
      'Content-Type: multipart/mixed; boundary=proof',
      '',
      '--proof',
      'Content-Type: text/plain; charset=utf-8',
      '',
      `Synthetic body ${index}`,
      '--proof',
      'Content-Type: application/octet-stream',
      `Content-Disposition: attachment; filename="${index}.bin"`,
      'Content-Transfer-Encoding: base64',
      '',
      lines,
      '--proof--',
      '',
    ].join('\r\n')
  );
  return {
    attachment,
    file: { name: `${run}-${index}.eml`, mimeType: 'message/rfc822', buffer: raw },
  };
}
const batch = (count, run, bytes = 4096) =>
  Array.from({ length: count }, (_, index) => eml(index, run, bytes));

async function ask(question = {}) {
  const response = await fetch(`${proof.origin}/proof`, {
    method: 'POST',
    body: JSON.stringify(question),
  });
  return response.json();
}
function call(user, path, init = {}) {
  const headers = { ...init.headers };
  if (user) headers.authorization = `Bearer ${user.token}`;
  return fetch(proof.origin + path, { ...init, headers });
}
async function newestJob() {
  const { jobs } = await (await call(proof.owner, '/email/imports')).json();
  return jobs[0];
}

const browser = await chromium.launch({
  executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH,
});
const errors = [];
/** What the service refused the page, for a failed run. */
const refusals = [];

/** The settings page as the owner; every request carries their session. */
async function open() {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 900 },
    extraHTTPHeaders: { authorization: `Bearer ${proof.owner.token}` },
  });
  const page = await context.newPage();
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('response', async (response) => {
    if (response.status() < 400) return;
    const path = new URL(response.url()).pathname;
    const body = await response.text().catch(() => '');
    refusals.push(`${response.status()} ${path} ${body.slice(0, 200)}`);
  });
  page.on('requestfailed', (request) =>
    refusals.push(`${request.failure()?.errorText} ${request.url()}`)
  );
  await page.addInitScript(() =>
    localStorage.setItem('interface-language-v1', 'en')
  );
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('https://**', (route) => route.abort());
  await page.route('**/__macro_dev/**', (route) => route.abort());
  await page.goto(
    `${proof.origin}/tests/functional/settings-navigation/index.html?inbox=${proof.owner.inbox}`
  );
  await page.getByRole('button', { name: 'Email', exact: true }).click();
  return page;
}
/** Counts as the English page writes them: 1,000. */
const shown = (count) => count.toLocaleString('en');
const button = (page, name) => page.getByRole('button', { name, exact: true });
const counts = (page, imported, failed, remaining) =>
  expect(
    page.getByText(
      `${shown(imported)} imported · ${shown(failed)} failed · ${shown(remaining)} remaining`
    )
  ).toBeVisible({ timeout: 300_000 });
async function plan(page, messages) {
  await page
    .locator('input[type="file"]')
    .setInputFiles(messages.map((message) => message.file));
  const confirm = button(
    page,
    `Import ${shown(messages.length)} message${messages.length === 1 ? '' : 's'}`
  );
  await expect(confirm).toBeEnabled({ timeout: 30_000 });
  return confirm;
}

async function contentMatches() {
  const page = await open();
  const messages = [...batch(3, 'content'), eml(3, 'content', 3 * 1024 * 1024)];
  const confirm = await plan(page, messages);
  expect((await ask()).messages).toBe(0);
  report('nothing_is_written_before_confirmation');

  // The first upload reaches the service, but its reply never comes back.
  await ask({ lose_reply: true });
  await confirm.click();
  await counts(page, 4, 0, 0);
  expect((await ask()).messages).toBe(4);
  report('lost_reply_creates_no_duplicate');

  const job = await newestJob();
  for (const [index, { entry, message_id }] of job.entries.entries()) {
    const { file, attachment } = messages[index];
    expect(entry.filename).toBe(file.name);
    const read = await call(proof.owner, `/email/messages/${message_id}/eml`);
    expect(read.status).toBe(200);
    expect(sha256(Buffer.from(await read.arrayBuffer()))).toBe(
      sha256(file.buffer)
    );
    const stored = await ask({ message: message_id });
    expect((await ask({ object: stored.source.key })).sha256).toBe(
      sha256(file.buffer)
    );
    expect(stored.attachments).toHaveLength(1);
    expect(stored.attachments[0].name).toBe(`${index}.bin`);
    expect((await ask({ object: stored.attachments[0].key })).sha256).toBe(
      sha256(attachment)
    );
  }
  report('originals_and_attachments_match', {
    messages: 4,
    largest_attachment_bytes: messages[3].attachment.length,
  });

  await denied(job);

  // Deleting an imported message is final: neither a retry nor a reload
  // brings it back.
  const deleted = job.entries[0];
  await ask({ delete_message: deleted.message_id });
  await button(page, 'Refresh').first().click();
  await expect(
    page.getByText(
      'Imported message was later deleted; retries will not recreate it.'
    )
  ).toBeVisible();
  const again = await call(
    proof.owner,
    `/email/imports/${job.id}/items/${deleted.entry.key}?receipt=item`,
    { method: 'PUT', body: messages[0].file.buffer }
  );
  expect(again.status).toBe(200);
  expect((await again.json()).item.deleted).toBe(true);
  expect((await ask()).messages).toBe(3);
  report('deleted_message_is_not_recreated');

  await rollBack(page, job);
  await page.context().close();
}

async function denied(job) {
  const item = `/email/imports/${job.id}/items/${job.entries[1].entry.key}`;
  const message = job.entries[1].message_id;
  const json = { 'content-type': 'application/json' };
  const requests = [
    ['GET', `/email/imports/${job.id}`],
    ['GET', item],
    ['PUT', `${item}?receipt=item`, 'x'],
    ['POST', `/email/imports/${job.id}/control`, '{"action":"cancel"}', json],
    ['GET', `/email/imports/${job.id}/rollback`],
    ['POST', `/email/imports/${job.id}/rollback`],
    ['GET', `/email/messages/${message}/eml`],
  ];
  const seen = { stranger: [], signed_out: [], program: [] };
  for (const [method, path, body, headers = {}] of requests) {
    const stranger = await call(proof.stranger, path, { method, body, headers });
    expect([403, 404], `${method} ${path}`).toContain(stranger.status);
    seen.stranger.push(stranger.status);
    const signedOut = await call(null, path, { method, body, headers });
    expect(signedOut.status, `${method} ${path}`).toBe(401);
    seen.signed_out.push(signedOut.status);
    if (!path.startsWith('/email/imports')) continue;
    // Code the owner runs carries their session and still may not import.
    const program = await call(proof.owner, path, {
      method,
      body,
      headers: { ...headers, 'x-macro-code-execution': 'true' },
    });
    expect(program.status, `${method} ${path}`).toBe(403);
    seen.program.push(program.status);
  }
  const listed = await (await call(proof.stranger, '/email/imports')).json();
  expect(listed.jobs).toEqual([]);
  expect((await ask()).messages).toBe(4);
  report('others_are_denied', seen);
}

async function rollBack(page, job) {
  // Star one message: it is the owner's now and has to stay.
  const starred = job.entries[1].message_id;
  await ask({ star_message: starred });
  await button(page, 'Roll back').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText('content-1.eml')).toBeVisible();
  expect((await ask()).messages).toBe(3);
  await dialog
    .getByRole('button', { name: 'Delete 2 messages', exact: true })
    .click();
  await expect(page.getByText('Rolled back: 2 removed · 1 kept')).toBeVisible();
  expect((await ask()).messages).toBe(1);
  const kept = await call(proof.owner, `/email/messages/${starred}/eml`);
  expect(kept.status).toBe(200);
  const second = await call(proof.owner, `/email/imports/${job.id}/rollback`, {
    method: 'POST',
  });
  expect(second.status).toBe(200);
  expect((await second.json()).removed).toBe(2);
  expect((await ask()).messages).toBe(1);
  report('rollback_removes_only_unchanged_messages_once');
}

async function pauseAndCancel() {
  const page = await open();
  const before = (await ask()).messages;
  const messages = batch(60, 'pause');
  await (await plan(page, messages)).click();
  await expect
    .poll(async () => (await ask()).messages, { intervals: [20] })
    .toBeGreaterThan(before + 2);
  await button(page, 'Pause').click();
  await expect(page.getByText('Import paused').first()).toBeVisible();
  const paused = await newestJob();
  expect(paused.state).toBe('paused');
  expect(paused.counts.pending).toBeGreaterThan(0);
  const refused = await call(
    proof.owner,
    `/email/imports/${paused.id}/items/${paused.entries.at(-1).entry.key}?receipt=item`,
    { method: 'PUT', body: messages.at(-1).file.buffer }
  );
  expect(refused.status).toBe(409);
  expect((await ask()).messages).toBe(before + paused.counts.imported);
  report('pause_stops_writes', { imported: paused.counts.imported });

  // A new tab knows nothing of the files; the saved plan does.
  await page.context().close();
  const reopened = await open();
  await button(reopened, 'View import').first().click();
  await reopened
    .locator('input[type="file"]')
    .setInputFiles(messages.map((message) => message.file));
  await button(
    reopened,
    `Continue with ${paused.counts.pending} messages`
  ).click();
  await expect
    .poll(async () => (await ask()).messages, { intervals: [20] })
    .toBeGreaterThan(before + paused.counts.imported + 2);
  report('resume_in_a_new_tab_continues');

  await button(reopened, 'Cancel remaining import').click();
  await expect(
    reopened.getByText('Remaining import cancelled').first()
  ).toBeVisible();
  const cancelled = await newestJob();
  expect(cancelled.state).toBe('cancelled');
  expect(cancelled.counts.pending).toBeGreaterThan(0);
  expect((await ask()).messages).toBe(before + cancelled.counts.imported);
  const restart = await call(
    proof.owner,
    `/email/imports/${cancelled.id}/control`,
    {
      method: 'POST',
      body: '{"action":"start"}',
      headers: { 'content-type': 'application/json' },
    }
  );
  expect(restart.status).toBe(409);
  report('cancel_keeps_imported_and_is_final', {
    imported: cancelled.counts.imported,
    pending: cancelled.counts.pending,
  });
  await reopened.context().close();
}

async function measure(size) {
  const page = await open();
  const messages = batch(size, `size${size}`);
  const bytes = messages.reduce((sum, m) => sum + m.file.buffer.length, 0);
  await ask({ reset: true });
  const planned = performance.now();
  const confirm = await plan(page, messages);
  const started = performance.now();
  await confirm.click();
  await counts(page, size, 0, 0);
  const finished = performance.now();
  const { traffic, database } = await ask();
  report('measured', {
    messages: size,
    mime_bytes: bytes,
    plan_seconds: +((started - planned) / 1000).toFixed(2),
    import_seconds: +((finished - started) / 1000).toFixed(2),
    http: traffic,
    database,
  });
  await page.context().close();
}

try {
  await contentMatches();
  await pauseAndCancel();
  for (const size of proof.sizes) await measure(size);
  expect(errors).toEqual([]);
  console.log(JSON.stringify({ ok: true }));
} catch (error) {
  console.log(JSON.stringify({ ok: false, refusals, errors }));
  throw error;
} finally {
  await browser.close();
}

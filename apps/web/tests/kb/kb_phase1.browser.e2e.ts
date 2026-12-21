import os from 'node:os';
import path from 'node:path';
import { expect, test } from '@playwright/test';

const EVIDENCE_DIR =
  process.env.KB_EVIDENCE_DIR ?? path.join(os.tmpdir(), 'kb-phase1-evidence');
const SEED_NOTE_ID = '019a0000-0000-7000-8000-000000000021';
const INITIAL_GROUP_ID = '019a0000-0000-7000-8000-000000000012';
const FIXTURE_URL = '/tests/kb/kb.html';

test.describe('Knowledge Base Phase 1 End-to-End', () => {
  test('desktop flows: 5-file capture, filing+tags, FTS rank search, smart group live count, .eml+SeeAlso+links, and Cmd+K', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        errors.push(msg.text());
        console.error('[kb-e2e console.error]', msg.text());
      }
    });
    page.on('pageerror', (err) => {
      errors.push(err.message);
      console.error('[kb-e2e pageerror]', err.message);
    });
    page.on('response', (res) => {
      if (res.status() >= 400) {
        errors.push(`HTTP ${res.status()} ${res.url()}`);
        console.error('[kb-e2e http]', res.status(), res.url());
      }
    });

    await page.setViewportSize({ width: 1360, height: 860 });
    await page.goto(FIXTURE_URL);
    await expect(page.getByTestId('kb-view')).toBeVisible({ timeout: 10_000 });
    await expect(page.getByTestId('kb-inbox-count')).toHaveText('0');

    // Flow 1: Universal Inbox multi-file capture (pdf, md, png, eml, txt) in < 2s.
    const startedAt = Date.now();
    await page.getByTestId('kb-file-input').setInputFiles([
      {
        name: 'research-brief.pdf',
        mimeType: 'application/pdf',
        buffer: Buffer.from(
          '%PDF-1.4\nLocal semantic indexing brief with vector retrieval research.\n%%EOF',
          'utf8'
        ),
      },
      {
        name: 'architecture-notes.md',
        mimeType: 'text/markdown',
        buffer: Buffer.from(
          `# Architecture Notes\nReferences seed baseline rox://kb/${SEED_NOTE_ID} and search ranking.\n`,
          'utf8'
        ),
      },
      {
        name: 'diagram.png',
        mimeType: 'image/png',
        buffer: Buffer.from([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13]),
      },
      {
        name: 'quarterly-update.eml',
        mimeType: 'message/rfc822',
        buffer: Buffer.from(
          [
            'From: product-leads@rox.one',
            'To: kb-team@rox.one',
            'Subject: Quarterly Knowledge Base Update',
            'Date: Sat, 12 Dec 2026 10:30:00 +0000',
            'Message-ID: <q4-update-001@rox.one>',
            '',
            `Hi team, please review our indexing brief and baseline note rox://kb/${SEED_NOTE_ID}.`,
          ].join('\r\n'),
          'utf8'
        ),
      },
      {
        name: 'summary.txt',
        mimeType: 'text/plain',
        buffer: Buffer.from(
          'Plain text summary of Knowledge Base Phase 1 research deliverables.',
          'utf8'
        ),
      },
    ]);

    for (const fileName of [
      'research-brief.pdf',
      'architecture-notes.md',
      'diagram.png',
      'quarterly-update.eml',
      'summary.txt',
    ]) {
      await expect(page.getByTestId('kb-record-list-pane')).toContainText(
        fileName
      );
    }
    expect(Date.now() - startedAt).toBeLessThan(2000);
    await expect(page.getByTestId('kb-inbox-count')).toHaveText('5');
    await page.screenshot({
      path: `${EVIDENCE_DIR}/inbox-5files.png`,
      fullPage: true,
    });

    // Flow 2: File research-brief.pdf to a Group and apply tag "research".
    const pdfRow = page
      .locator('[data-testid^="kb-record-row-"]')
      .filter({ hasText: 'research-brief.pdf' })
      .first();
    await pdfRow.click();
    await expect(page.getByTestId('kb-inspector-title')).toHaveText(
      'research-brief.pdf'
    );
    await page.getByTestId(`kb-file-to-group-${INITIAL_GROUP_ID}`).click();
    await expect(page.getByTestId('kb-inbox-count')).toHaveText('4');

    await page
      .getByRole('radiogroup', { name: 'Inspector tabs' })
      .getByText('Tags', { exact: true })
      .click();
    await page.getByTestId('kb-tag-input').fill('research');
    await page.getByTestId('kb-add-tag-btn').click();
    await expect(page.getByTestId('kb-tag-badge-research')).toBeVisible();

    await page.getByTestId(`kb-nav-group-${INITIAL_GROUP_ID}`).click();
    await expect(page.getByTestId('kb-record-list-pane')).toContainText(
      'research-brief.pdf'
    );

    // Flow 3: FTS content + filename search with explicit rank display.
    await page.getByTestId('kb-sort-rank').click();
    await page.getByTestId('kb-search-input').fill('semantic indexing');
    const searchRow = page
      .locator('[data-testid^="kb-record-row-"]')
      .filter({ hasText: 'research-brief.pdf' })
      .first();
    await expect(searchRow).toBeVisible();
    await expect(searchRow).toContainText(/0\.\d{2}/);
    await page.getByTestId('kb-search-input').fill('');

    // Flow 4: Create Smart Group "pdf + tag:research" and observe live count update 1 -> 2.
    await page.getByTestId('kb-new-smart-group-btn').click();
    await page.getByTestId('kb-dialog-sg-name').fill('Research PDFs');
    await page.getByTestId('kb-dialog-sg-tags').fill('research');
    await page.getByTestId('kb-dialog-sg-types').fill('pdf');
    await page.getByTestId('kb-dialog-sg-submit').click();

    const smartGroupNav = page
      .locator('[data-testid^="kb-nav-smart-group-"]')
      .filter({ hasText: 'Research PDFs' })
      .first();
    await expect(smartGroupNav).toBeVisible();
    await expect(smartGroupNav).toContainText('1');

    // Ingest a second PDF and tag it "research" -> Smart Group live count updates to 2.
    await page.getByTestId('kb-nav-inbox').click();
    await page.getByTestId('kb-file-input').setInputFiles([
      {
        name: 'vector-eval-report.pdf',
        mimeType: 'application/pdf',
        buffer: Buffer.from(
          '%PDF-1.4\nVector HNSW benchmark and FTS hybrid ranking study.\n%%EOF',
          'utf8'
        ),
      },
    ]);
    const secondPdfRow = page
      .locator('[data-testid^="kb-record-row-"]')
      .filter({ hasText: 'vector-eval-report.pdf' })
      .first();
    await secondPdfRow.click();
    await page
      .getByRole('radiogroup', { name: 'Inspector tabs' })
      .getByText('Tags', { exact: true })
      .click();
    await page.getByTestId('kb-tag-input').fill('research');
    await page.getByTestId('kb-add-tag-btn').click();

    await expect(smartGroupNav).toContainText('2');
    await smartGroupNav.click();
    await expect(page.getByTestId('kb-record-list-pane')).toContainText(
      'research-brief.pdf'
    );
    await expect(page.getByTestId('kb-record-list-pane')).toContainText(
      'vector-eval-report.pdf'
    );
    await page.screenshot({
      path: `${EVIDENCE_DIR}/smart-group-live-count.png`,
      fullPage: true,
    });

    // Flow 5: .eml preview headers, Copy Item Link (rox://kb/<id>), inbound+outbound Links, See Also.
    await page.getByTestId('kb-nav-inbox').click();
    const emlRow = page
      .locator('[data-testid^="kb-record-row-"]')
      .filter({ hasText: 'quarterly-update.eml' })
      .first();
    await emlRow.click();

    const emlUri = (
      await page.getByTestId('kb-inspector-uri').textContent()
    )?.trim();
    expect(emlUri).toMatch(/^rox:\/\/kb\/[a-zA-Z0-9-]+$/);

    await page.getByTestId('kb-copy-item-link-btn').click();
    await expect
      .poll(() => page.evaluate(() => document.body.dataset.copied))
      .toBe(emlUri);

    await page
      .getByRole('radiogroup', { name: 'Inspector tabs' })
      .getByText('Preview', { exact: true })
      .click();
    const previewPane = page.getByTestId('kb-preview-content');
    await expect(previewPane).toContainText('Quarterly Knowledge Base Update');
    await expect(previewPane).toContainText('product-leads@rox.one');
    await expect(previewPane).toContainText('kb-team@rox.one');

    // Create a follow-up quick note referencing emlUri so Links shows both inbound + outbound @links.
    await page.getByTestId('kb-quick-note-btn').click();
    await page.getByTestId('kb-dialog-capture-title').fill('Follow-up Summary');
    await page
      .getByTestId('kb-dialog-capture-content')
      .fill(`Cross-link back to ${emlUri} with indexing brief follow-up.`);
    await page.getByTestId('kb-dialog-capture-submit').click();

    await emlRow.click();
    await page
      .getByRole('radiogroup', { name: 'Inspector tabs' })
      .getByText('Links', { exact: true })
      .click();
    const linksContent = page.getByTestId('kb-links-content');
    await expect(linksContent).toContainText('local-indexing-baseline.md');
    await expect(linksContent).toContainText('Follow-up Summary');

    await page
      .getByRole('radiogroup', { name: 'Inspector tabs' })
      .getByText('See Also', { exact: true })
      .click();
    const seeAlsoContent = page.getByTestId('kb-seealso-content');
    await expect(
      seeAlsoContent.locator('[data-testid^="kb-seealso-item-"]').first()
    ).toBeVisible();
    await expect(seeAlsoContent).toContainText(/0\.\d{2}/);
    await page.screenshot({
      path: `${EVIDENCE_DIR}/inspector-eml-seealso.png`,
      fullPage: true,
    });

    // Flow 6: Cmd+K search, URI scheme check (canonical vs rejected), Copy & Reveal in Group.
    await page.getByTestId('kb-cmdk-trigger').click();
    await expect(page.getByTestId('kb-cmdk-modal')).toBeVisible();

    // Reject x-devonthink* legacy schemes cleanly.
    await page.getByTestId('kb-cmdk-input').fill('x-devonthink-item://123');
    await expect(page.getByTestId('kb-cmdk-uri-rejected')).toBeVisible();

    // Search tagged records via tag:research.
    await page.getByTestId('kb-cmdk-input').fill('tag:research');
    const cmdkRow = page
      .locator('[data-testid^="kb-cmdk-row-"]')
      .filter({ hasText: 'research-brief.pdf' })
      .first();
    await expect(cmdkRow).toBeVisible();
    await expect(cmdkRow).toContainText(/0\.\d{2}/);
    await page.screenshot({
      path: `${EVIDENCE_DIR}/cmdk-kb-search.png`,
      fullPage: true,
    });

    await cmdkRow.locator('[data-testid^="cmdk-kb-copy-"]').click();
    await expect
      .poll(() => page.evaluate(() => document.body.dataset.copied))
      .toMatch(/^rox:\/\/kb\//);

    await cmdkRow.locator('[data-testid^="cmdk-kb-reveal-"]').click();
    await expect(page.getByTestId('kb-inspector-title')).toHaveText(
      'research-brief.pdf'
    );

    expect(errors).toEqual([]);
  });

  test('mobile 390x844 + Russian locale renders MobileDrawer cleanly with zero console errors', async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        errors.push(msg.text());
        console.error('[kb-e2e console.error]', msg.text());
      }
    });
    page.on('pageerror', (err) => {
      errors.push(err.message);
      console.error('[kb-e2e pageerror]', err.message);
    });
    page.on('response', (res) => {
      if (res.status() >= 400) {
        errors.push(`HTTP ${res.status()} ${res.url()}`);
        console.error('[kb-e2e http]', res.status(), res.url());
      }
    });

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${FIXTURE_URL}?lang=ru`);
    await expect(page.getByTestId('kb-view')).toBeVisible();
    await expect(page.getByTestId('kb-record-list-pane')).toContainText(
      'Заметка / URL'
    );

    await page.getByTestId('kb-mobile-nav-trigger').click();
    const drawer = page.getByTestId('kb-mobile-drawer');
    await expect(drawer).toBeVisible();
    await expect(drawer).toContainText('Навигация по базе знаний');
    await expect(drawer).toContainText('Входящие');
    await expect(drawer).toContainText('Смарт-группы');

    await page.screenshot({
      path: `${EVIDENCE_DIR}/ru-locale-mobile.png`,
      fullPage: true,
    });

    expect(errors).toEqual([]);
  });
});

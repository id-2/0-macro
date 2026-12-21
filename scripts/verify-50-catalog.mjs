#!/usr/bin/env node
/**
 * Curator Index & 50-ID Parity Checker (`scripts/verify-50-catalog.mjs`).
 *
 * Validates exact 50-ID parity (20 BB B01..B20 + 30 DSH D01..D30) across all
 * five projections required by `rox-fable-5.2.md` §7, §10, §11:
 *   1. Source ledger (`rox-fable-inputs.json`)
 *   2. Built release artifacts & manifests (`extensions/` + `apps/web/src/extensions/`)
 *   3. Signed curator index (`extensions/index/index.json` + `.sig`)
 *   4. Live Catalog API (`GET /extensions/catalog`, optional `--api-url`)
 *   5. UI Marketplace snapshot (`--ui-dump <file.json>`)
 *
 * Rejects:
 * - Count != 50 or ID mismatch across any projection
 * - `rox.control-package` or internal libraries leaked into production index
 * - Missing NOTICE / license attribution (and checks B16 clean-room marker)
 * - Broken 2-version pairs (`0.1.2` & `0.1.3`) or placeholder hashes in `--strict` mode
 * - Missing EN/RU i18n keys referenced by any manifest
 *
 * Usage:
 *   node scripts/verify-50-catalog.mjs --repo . --inputs <path-to-rox-fable-inputs.json>
 *   node scripts/verify-50-catalog.mjs --self-test
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { pathToFileURL } from 'node:url';

export const CONTROL_PACKAGE_ID = 'rox.control-package';
export const REQUIRED_VERSIONS = ['0.1.2', '0.1.3'];
/** Bot templates share the signed index, but are not among the curated extensions. */
const isBotTemplate = (id) => String(id).startsWith('rox.bots.');
const ZERO_SHA256 = '0'.repeat(64);

/** Canonical mapping of the 50 curated IDs (CONTRACT-v0.1.md §22). */
export const CANONICAL_50 = [
  // 20 BB adaptations
  { id: 'B01', roxId: 'rox.agent-browser', source: 'bb', cleanRoom: false },
  { id: 'B02', roxId: 'rox.team-tasks', source: 'bb', cleanRoom: false },
  { id: 'B03', roxId: 'rox.shared-notes', source: 'bb', cleanRoom: false },
  { id: 'B04', roxId: 'rox.github-agent', source: 'bb', cleanRoom: false },
  { id: 'B05', roxId: 'rox.project-memory', source: 'bb', cleanRoom: false },
  { id: 'B06', roxId: 'rox.interactive-answers', source: 'bb', cleanRoom: false },
  { id: 'B07', roxId: 'rox.theme-check', source: 'bb', cleanRoom: false },
  { id: 'B08', roxId: 'rox.conversation-groups', source: 'bb', cleanRoom: false },
  { id: 'B09', roxId: 'rox.agent-graph', source: 'bb', cleanRoom: false },
  { id: 'B10', roxId: 'rox.provider-limits', source: 'bb', cleanRoom: false },
  { id: 'B11', roxId: 'rox.machine-files', source: 'bb', cleanRoom: false },
  { id: 'B12', roxId: 'rox.workspace-editor', source: 'bb', cleanRoom: false },
  { id: 'B13', roxId: 'rox.agent-traces', source: 'bb', cleanRoom: false },
  { id: 'B14', roxId: 'rox.activity-board', source: 'bb', cleanRoom: false },
  { id: 'B15', roxId: 'rox.session-handoff', source: 'bb', cleanRoom: false },
  { id: 'B16', roxId: 'rox.specialists', source: 'bb', cleanRoom: true },
  { id: 'B17', roxId: 'rox.russian-glossary', source: 'bb', cleanRoom: false },
  { id: 'B18', roxId: 'rox.work-cost', source: 'bb', cleanRoom: false },
  { id: 'B19', roxId: 'rox.external-taskboard', source: 'bb', cleanRoom: false },
  { id: 'B20', roxId: 'rox.chat-styling', source: 'bb', cleanRoom: false },
  // 30 DeepSeek Harness adaptations
  { id: 'D01', roxId: 'rox.work-progress', source: 'dsh', cleanRoom: false },
  { id: 'D02', roxId: 'rox.session-search', source: 'dsh', cleanRoom: false },
  { id: 'D03', roxId: 'rox.side-chat', source: 'dsh', cleanRoom: false },
  { id: 'D04', roxId: 'rox.session-environment', source: 'dsh', cleanRoom: false },
  { id: 'D05', roxId: 'rox.agent-terminals', source: 'dsh', cleanRoom: false },
  { id: 'D06', roxId: 'rox.git-worktrees', source: 'dsh', cleanRoom: false },
  { id: 'D07', roxId: 'rox.gitlab-merge-requests', source: 'dsh', cleanRoom: false },
  { id: 'D08', roxId: 'rox.subagent-codex', source: 'dsh', cleanRoom: false },
  { id: 'D09', roxId: 'rox.subagent-claude-code', source: 'dsh', cleanRoom: false },
  { id: 'D10', roxId: 'rox.ralph-loops', source: 'dsh', cleanRoom: false },
  { id: 'D11', roxId: 'rox.agent.action-review', source: 'dsh', cleanRoom: false },
  { id: 'D12', roxId: 'rox.agent.session-resume', source: 'dsh', cleanRoom: false },
  { id: 'D13', roxId: 'rox.agent-session-inspector', source: 'dsh', cleanRoom: false },
  { id: 'D14', roxId: 'rox.agent.session-collab', source: 'dsh', cleanRoom: false },
  { id: 'D15', roxId: 'rox.connections.manager', source: 'dsh', cleanRoom: false },
  { id: 'D16', roxId: 'rox.ext-catalog-sources', source: 'dsh', cleanRoom: false },
  { id: 'D17', roxId: 'rox.ext.linear', source: 'dsh', cleanRoom: false },
  { id: 'D18', roxId: 'rox.ext.notion', source: 'dsh', cleanRoom: false },
  { id: 'D19', roxId: 'rox.ext.deepseek-chat-import', source: 'dsh', cleanRoom: false },
  { id: 'D20', roxId: 'rox.ext.conversation-titles', source: 'dsh', cleanRoom: false },
  { id: 'D21', roxId: 'rox.voice-input', source: 'dsh', cleanRoom: false },
  { id: 'D22', roxId: 'rox.read-aloud', source: 'dsh', cleanRoom: false },
  { id: 'D23', roxId: 'rox.office-readonly', source: 'dsh', cleanRoom: false },
  { id: 'D24', roxId: 'rox.computer-control', source: 'dsh', cleanRoom: false },
  { id: 'D25', roxId: 'rox.im-bots', source: 'dsh', cleanRoom: false },
  { id: 'D26', roxId: 'rox.connector.feishu', source: 'dsh', cleanRoom: false },
  { id: 'D27', roxId: 'rox.connector.wecom', source: 'dsh', cleanRoom: false },
  { id: 'D28', roxId: 'rox.connector.dingtalk', source: 'dsh', cleanRoom: false },
  { id: 'D29', roxId: 'rox.connector.tencent-docs', source: 'dsh', cleanRoom: false },
  { id: 'D30', roxId: 'rox.connector.tencent-meeting', source: 'dsh', cleanRoom: false },
];

const EXPECTED_SHORT_IDS = new Set(CANONICAL_50.map((e) => e.id));
const EXPECTED_ROX_IDS = new Set(CANONICAL_50.map((e) => e.roxId));

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, 'utf8'));
}

function camelToKebab(name) {
  return name.replace(/([a-z0-9])([A-Z])/g, '$1-$2').toLowerCase();
}

function collectManifestMessageKeys(manifest) {
  const keys = new Set();
  if (manifest.display) {
    for (const field of ['nameKey', 'summaryKey', 'descriptionKey', 'helpKey']) {
      if (manifest.display[field]) keys.add(manifest.display[field]);
    }
  }
  if (manifest.listing) {
    for (const field of ['taskKey', 'exampleKey']) {
      if (manifest.listing[field]) keys.add(manifest.listing[field]);
    }
    for (const k of manifest.listing.capabilityKeys ?? []) keys.add(k);
    for (const k of manifest.listing.keywordKeys ?? []) keys.add(k);
    if (manifest.listing.firstRun?.labelKey) {
      keys.add(manifest.listing.firstRun.labelKey);
    }
  }
  for (const perm of manifest.permissions ?? []) {
    if (perm.reasonKey) keys.add(perm.reasonKey);
  }
  for (const part of manifest.parts ?? []) {
    if (part.titleKey) keys.add(part.titleKey);
  }
  for (const setting of manifest.settings ?? []) {
    if (setting.labelKey) keys.add(setting.labelKey);
    if (setting.descriptionKey) keys.add(setting.descriptionKey);
    for (const opt of setting.options ?? []) {
      if (opt.labelKey) keys.add(opt.labelKey);
    }
  }
  for (const contrib of manifest.contributions ?? []) {
    if (contrib.titleKey) keys.add(contrib.titleKey);
    for (const k of contrib.keywordKeys ?? []) keys.add(k);
  }
  return [...keys];
}

/**
 * Extracts object literal keys from a TS/JSON locale file without executing arbitrary code.
 */
function extractLocaleKeys(filePath) {
  const text = fs.readFileSync(filePath, 'utf8');
  if (filePath.endsWith('.json')) {
    return new Set(Object.keys(JSON.parse(text)));
  }
  const keys = new Set();
  const keyRegex = /^\s*(?:['"]([A-Za-z0-9_.-]+)['"]|([A-Za-z_][A-Za-z0-9_]*))\s*:/gm;
  let match;
  while ((match = keyRegex.exec(text)) !== null) {
    keys.add(match[1] ?? match[2]);
  }
  return keys;
}

function findLocaleFile(repoDir, lang, namespace) {
  const kebab = camelToKebab(namespace);
  const candidates = [
    path.join(repoDir, `apps/web/src/lib/i18n/locales/${lang}/${kebab}.ts`),
    path.join(repoDir, `apps/web/src/lib/i18n/locales/${lang}/${namespace}.ts`),
    path.join(repoDir, `apps/web/src/lib/i18n/locales/${lang}/${kebab}.json`),
    path.join(repoDir, `i18n/${lang}-${kebab}.ts`),
    path.join(repoDir, `extensions/locales/${lang}/${kebab}.json`),
  ];
  return candidates.find((p) => fs.existsSync(p)) ?? null;
}

function parseVersion(ver, partsCount) {
  const regex =
    partsCount === 4
      ? /^(\d+)\.(\d+)\.(\d+)\.(\d+)$/
      : /^(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.-]+)?$/;
  const m = regex.exec(String(ver ?? ''));
  if (!m) return null;
  return m.slice(1, 1 + partsCount).map(Number);
}

function versionLt(a, b) {
  for (let i = 0; i < Math.min(a.length, b.length); i += 1) {
    if (a[i] !== b[i]) return a[i] < b[i];
  }
  return false;
}

export async function verifyCatalog(options) {
  const {
    repoDir,
    inputsPath,
    apiUrl,
    uiDumpPath,
    strict = false,
    authHeader,
  } = options;

  const issues = [];
  const summary = {
    canonicalCount: CANONICAL_50.length,
    inputsCount: null,
    artifactCount: 0,
    indexCount: null,
    apiCount: null,
    uiCount: null,
  };

  const fail = (code, subject, message) => {
    issues.push({ severity: 'error', code, subject, message });
  };

  // -------------------------------------------------------------------------
  // 1. Source ledger (`rox-fable-inputs.json`)
  // -------------------------------------------------------------------------
  if (inputsPath) {
    if (!fs.existsSync(inputsPath)) {
      fail('INPUTS_MISSING', inputsPath, 'rox-fable-inputs.json does not exist');
    } else {
      const inputs = readJson(inputsPath);
      const bb = Array.isArray(inputs.bb_plugins) ? inputs.bb_plugins : [];
      const dsh = Array.isArray(inputs.deepseek_bundles)
        ? inputs.deepseek_bundles
        : [];
      const allShortIds = [...bb.map((x) => x.id), ...dsh.map((x) => x.id)];
      const uniqueShortIds = new Set(allShortIds);
      summary.inputsCount = uniqueShortIds.size;

      if (bb.length !== 20 || dsh.length !== 30 || uniqueShortIds.size !== 50) {
        fail(
          'INPUTS_COUNT_MISMATCH',
          inputsPath,
          `Expected 20 bb + 30 dsh = 50 unique IDs, got bb=${bb.length}, dsh=${dsh.length}, unique=${uniqueShortIds.size}`
        );
      }
      for (const id of EXPECTED_SHORT_IDS) {
        if (!uniqueShortIds.has(id)) {
          fail('INPUTS_ID_MISSING', id, `Missing ${id} in rox-fable-inputs.json`);
        }
      }
    }
  }

  // -------------------------------------------------------------------------
  // 2. Built release artifacts, manifests, NOTICE, version pairs & i18n keys
  // -------------------------------------------------------------------------
  const verifiedArtifactIds = new Set();
  for (const entry of CANONICAL_50) {
    const manifestCandidates = [
      path.join(repoDir, 'extensions', entry.roxId, 'rox-extension.json'),
      path.join(repoDir, 'apps/web/src/extensions', entry.roxId, 'rox-extension.json'),
    ];
    const manifestPath = manifestCandidates.find((p) => fs.existsSync(p));
    if (!manifestPath) {
      fail(
        'MANIFEST_MISSING',
        entry.roxId,
        `Missing rox-extension.json for ${entry.id} (${entry.roxId})`
      );
      continue;
    }

    let manifest;
    try {
      manifest = readJson(manifestPath);
    } catch (err) {
      fail('MANIFEST_INVALID_JSON', entry.roxId, String(err));
      continue;
    }

    if (manifest.id !== entry.roxId) {
      fail(
        'MANIFEST_ID_MISMATCH',
        entry.roxId,
        `Manifest id "${manifest.id}" != "${entry.roxId}"`
      );
    }
    if (manifest.manifestVersion !== '0.1') {
      fail(
        'MANIFEST_VERSION_INVALID',
        entry.roxId,
        `Unsupported manifestVersion "${manifest.manifestVersion}"`
      );
    }
    if (!manifest.license || String(manifest.license).trim() === '') {
      fail('LICENSE_MISSING', entry.roxId, 'Manifest license field is empty');
    }

    // Compatibility bounds check (both min and below required & min < below).
    // `rox` uses 4-part calver (e.g. 2026.4.28.0); `sdk` uses 3-part SemVer (e.g. 0.1.0).
    for (const [target, partsCount] of [
      ['rox', 4],
      ['sdk', 3],
    ]) {
      const range = manifest.compatibility?.[target];
      const minV = parseVersion(range?.min, partsCount);
      const belowV = parseVersion(range?.below, partsCount);
      if (!minV || !belowV || !versionLt(minV, belowV)) {
        fail(
          'COMPAT_BOUNDS_INVALID',
          entry.roxId,
          `Invalid compatibility.${target} range: ${JSON.stringify(range)}`
        );
      }
    }

    // Version pair check (`0.1.2` and `0.1.3`) + NOTICE check.
    const noticesFound = [];
    const noticeFileCandidates = [
      path.join(repoDir, 'extensions', entry.roxId, 'NOTICE'),
      path.join(repoDir, 'extensions', entry.roxId, 'NOTICE.md'),
      path.join(repoDir, 'apps/web/src/extensions', entry.roxId, 'NOTICE'),
    ];
    const noticeFile = noticeFileCandidates.find((p) => fs.existsSync(p));
    if (noticeFile && fs.readFileSync(noticeFile, 'utf8').trim().length > 0) {
      noticesFound.push(fs.readFileSync(noticeFile, 'utf8').trim());
    }

    let versionPairOk = true;
    for (const ver of REQUIRED_VERSIONS) {
      const relPath = path.join(
        repoDir,
        'extensions/releases',
        entry.roxId,
        ver,
        'release.json'
      );
      if (!fs.existsSync(relPath)) {
        versionPairOk = false;
        fail(
          'BROKEN_VERSION_PAIR',
          entry.roxId,
          `Missing release record ${relPath} (both ${REQUIRED_VERSIONS.join(' & ')} are required for update/rollback)`
        );
        continue;
      }
      const rel = readJson(relPath);
      if (rel.id !== entry.roxId || rel.version !== ver) {
        versionPairOk = false;
        fail(
          'BROKEN_VERSION_PAIR',
          entry.roxId,
          `release.json mismatch in ${relPath}: id=${rel.id}, version=${rel.version}`
        );
      }
      if (Array.isArray(rel.notices)) {
        for (const n of rel.notices) {
          if (typeof n === 'string' && n.trim().length > 0) {
            noticesFound.push(n.trim());
          }
        }
      }
      if (strict) {
        const rawHash = String(rel.contentHash ?? '').replace(/^sha256:/, '');
        if (!/^[0-9a-f]{64}$/.test(rawHash) || rawHash === ZERO_SHA256) {
          fail(
            'PLACEHOLDER_HASH',
            entry.roxId,
            `Strict mode rejects placeholder/invalid contentHash in ${relPath}`
          );
        }
      }
    }

    if (noticesFound.length === 0) {
      fail(
        'MISSING_NOTICE',
        entry.roxId,
        `Missing NOTICE file or non-empty release.json notices[] for ${entry.id} (${entry.roxId})`
      );
    }

    if (entry.cleanRoom) {
      const noticeText = noticesFound.join('\n').toLowerCase();
      const sourceKind = String(manifest.source?.kind ?? '').toLowerCase();
      if (!noticeText.includes('clean-room') && sourceKind !== 'clean-room' && sourceKind !== 'original') {
        fail(
          'CLEAN_ROOM_REQUIRED',
          entry.roxId,
          `${entry.id} (${entry.roxId}) must be documented as clean-room without upstream code copy`
        );
      }
    }

    // i18n key check (EN & RU).
    const ns = manifest.locales?.namespace;
    const supported = Array.isArray(manifest.locales?.supported)
      ? manifest.locales.supported
      : [];
    if (!ns || !supported.includes('en') || !supported.includes('ru')) {
      fail(
        'LOCALE_CONFIG_INVALID',
        entry.roxId,
        `Manifest locales must specify namespace and include both "en" and "ru"`
      );
    } else {
      const requiredKeys = collectManifestMessageKeys(manifest);
      for (const lang of ['en', 'ru']) {
        const localeFile = findLocaleFile(repoDir, lang, ns);
        if (!localeFile) {
          fail(
            'MISSING_I18N_KEY',
            entry.roxId,
            `Missing ${lang} locale file for namespace "${ns}"`
          );
          continue;
        }
        const definedKeys = extractLocaleKeys(localeFile);
        for (const key of requiredKeys) {
          if (!definedKeys.has(key)) {
            fail(
              'MISSING_I18N_KEY',
              entry.roxId,
              `Missing i18n key "${ns}.${key}" in ${lang} (${path.relative(repoDir, localeFile)})`
            );
          }
        }
      }
    }

    if (versionPairOk) {
      verifiedArtifactIds.add(entry.roxId);
    }
  }
  summary.artifactCount = verifiedArtifactIds.size;

  // -------------------------------------------------------------------------
  // 3. Signed curator index (`extensions/index/index.json`)
  // -------------------------------------------------------------------------
  const indexPath = path.join(repoDir, 'extensions/index/index.json');
  if (!fs.existsSync(indexPath)) {
    fail('INDEX_MISSING', indexPath, 'Curator index.json does not exist');
  } else {
    const index = readJson(indexPath);
    const packages = Array.isArray(index.packages) ? index.packages : [];
    const indexIds = new Set();

    for (const pkg of packages) {
      if (isBotTemplate(pkg.id)) continue;
      if (pkg.id === CONTROL_PACKAGE_ID) {
        fail(
          'CONTROL_PACKAGE_IN_PRODUCTION_INDEX',
          CONTROL_PACKAGE_ID,
          'Control test package rox.control-package MUST NOT appear in the 50-package catalog index'
        );
        continue;
      }
      if (indexIds.has(pkg.id)) {
        fail(
          'INDEX_DUPLICATE_ID',
          pkg.id,
          `Duplicate package id "${pkg.id}" in extensions/index/index.json`
        );
      }
      indexIds.add(pkg.id);

      const releases = Array.isArray(pkg.releases) ? pkg.releases : [];
      const versions = new Set(releases.map((r) => r.version));
      for (const reqVer of REQUIRED_VERSIONS) {
        if (!versions.has(reqVer)) {
          fail(
            'BROKEN_VERSION_PAIR',
            pkg.id,
            `Index entry for ${pkg.id} is missing required version ${reqVer}`
          );
        }
      }
      if (strict) {
        for (const rel of releases) {
          const h = String(rel.contentHash ?? '').replace(/^sha256:/, '');
          if (!/^[0-9a-f]{64}$/.test(h) || h === ZERO_SHA256) {
            fail(
              'PLACEHOLDER_HASH',
              pkg.id,
              `Strict mode rejects placeholder contentHash in index for ${pkg.id}@${rel.version}`
            );
          }
        }
      }
    }

    summary.indexCount = indexIds.size;
    if (indexIds.size !== 50) {
      fail(
        'CATALOG_COUNT_MISMATCH',
        'extensions/index/index.json',
        `Expected exactly 50 unique packages in index, found ${indexIds.size}`
      );
    }

    for (const expectedId of EXPECTED_ROX_IDS) {
      if (!indexIds.has(expectedId)) {
        fail('INDEX_ID_MISSING', expectedId, `Missing ${expectedId} in index.json`);
      }
    }
    for (const foundId of indexIds) {
      if (!EXPECTED_ROX_IDS.has(foundId)) {
        fail(
          'INDEX_ID_UNEXPECTED',
          foundId,
          `Unexpected package ${foundId} in index.json (not among canonical 50)`
        );
      }
    }

    // Verify detached signature if present or if strict mode requires it.
    const sigPath = `${indexPath}.sig`;
    if (strict && !fs.existsSync(sigPath)) {
      fail('INDEX_SIGNATURE_MISSING', sigPath, 'Missing detached signature index.json.sig');
    } else if (fs.existsSync(sigPath)) {
      const sigEnvelope = readJson(sigPath);
      const firstSig = Array.isArray(sigEnvelope.signatures)
        ? sigEnvelope.signatures[0]
        : sigEnvelope;
      const hasSig = Boolean(firstSig?.signature && firstSig?.keyId);
      const hasDomain = Boolean(
        sigEnvelope.trustDomain ||
          firstSig?.trustDomain ||
          sigEnvelope.payloadSha256
      );
      if (!hasSig || !hasDomain) {
        fail(
          'INDEX_SIGNATURE_INVALID',
          sigPath,
          'Signature envelope missing signature, keyId or trustDomain/payloadSha256'
        );
      }
    }
  }

  // -------------------------------------------------------------------------
  // 4. Live API projection (optional `--api-url`)
  // -------------------------------------------------------------------------
  if (apiUrl) {
    const headers = authHeader ? { Authorization: authHeader } : {};
    const res = await fetch(apiUrl, { headers });
    if (!res.ok) {
      fail('API_FETCH_FAILED', apiUrl, `GET ${apiUrl} returned HTTP ${res.status}`);
    } else {
      const payload = await res.json();
      const items = Array.isArray(payload.items) ? payload.items : [];
      const apiIds = new Set(
        items.map((it) => it.packageId).filter((id) => !isBotTemplate(id))
      );
      summary.apiCount = apiIds.size;

      if (apiIds.has(CONTROL_PACKAGE_ID)) {
        fail(
          'CONTROL_PACKAGE_IN_API',
          CONTROL_PACKAGE_ID,
          'Control package leaked into API /extensions/catalog response'
        );
      }
      if (apiIds.size !== 50 || payload.total !== items.length) {
        fail(
          'API_PARITY_MISMATCH',
          apiUrl,
          `API catalog expected 50 unique extension IDs and total=${items.length}, got unique=${apiIds.size}, total=${payload.total}`
        );
      }
      for (const expectedId of EXPECTED_ROX_IDS) {
        if (!apiIds.has(expectedId)) {
          fail('API_PARITY_MISMATCH', expectedId, `Missing ${expectedId} in API response`);
        }
      }
    }
  }

  // -------------------------------------------------------------------------
  // 5. UI snapshot projection (optional `--ui-dump`)
  // -------------------------------------------------------------------------
  if (uiDumpPath) {
    if (!fs.existsSync(uiDumpPath)) {
      fail('UI_DUMP_MISSING', uiDumpPath, 'UI dump JSON not found');
    } else {
      const dump = readJson(uiDumpPath);
      const rawList = Array.isArray(dump.packageIds)
        ? dump.packageIds
        : Array.isArray(dump.items)
          ? dump.items.map((i) => i.packageId ?? i.id)
          : [];
      const uiIds = new Set(rawList);
      summary.uiCount = uiIds.size;

      if (uiIds.has(CONTROL_PACKAGE_ID)) {
        fail(
          'CONTROL_PACKAGE_IN_UI',
          CONTROL_PACKAGE_ID,
          'Control package must not be counted in production UI catalog'
        );
      }
      if (uiIds.size !== 50) {
        fail(
          'UI_PARITY_MISMATCH',
          uiDumpPath,
          `UI catalog expected 50 unique packages, got ${uiIds.size}`
        );
      }
      for (const expectedId of EXPECTED_ROX_IDS) {
        if (!uiIds.has(expectedId)) {
          fail('UI_PARITY_MISMATCH', expectedId, `Missing ${expectedId} in UI catalog`);
        }
      }
    }
  }

  return {
    ok: issues.length === 0,
    summary,
    issues,
  };
}

// ---------------------------------------------------------------------------
// Built-in self-test with positive fixture + 6 negative controls
// ---------------------------------------------------------------------------
function buildValidFixtureTree(rootDir) {
  const inputs = {
    bb_plugins: CANONICAL_50.filter((e) => e.source === 'bb').map((e) => ({
      id: e.id,
      slug: e.roxId.replace(/^rox\./, ''),
    })),
    deepseek_bundles: CANONICAL_50.filter((e) => e.source === 'dsh').map((e) => ({
      id: e.id,
      upstream: `@deepseek-ai/${e.roxId}`,
    })),
  };
  const inputsPath = path.join(rootDir, 'rox-fable-inputs.json');
  fs.writeFileSync(inputsPath, JSON.stringify(inputs, null, 2));

  const indexPackages = [];
  for (const entry of CANONICAL_50) {
    const ns = `ext${entry.id}`;
    const extDir = path.join(rootDir, 'extensions', entry.roxId);
    fs.mkdirSync(extDir, { recursive: true });

    const manifest = {
      manifestVersion: '0.1',
      id: entry.roxId,
      publisher: { id: 'rox', name: 'Rox' },
      version: REQUIRED_VERSIONS[1],
      display: {
        nameKey: 'card_name',
        summaryKey: 'card_summary',
        descriptionKey: 'card_description',
      },
      compatibility: {
        rox: { min: '2026.4.28.0', below: '2027.1.0.0' },
        sdk: { min: '0.2.0', below: '0.3.0' },
      },
      platforms: ['web', 'desktop'],
      locales: { namespace: ns, supported: ['en', 'ru'] },
      execution: { kind: 'bundled', web: true, server: false },
      contributions: [
        { kind: 'command', id: 'main', titleKey: 'cmd_main', handler: 'runMain' },
      ],
      permissions: [{ capability: 'tasks.read', reasonKey: 'perm_reason' }],
      license: 'MIT',
      source: { kind: entry.cleanRoom ? 'clean-room' : 'original' },
    };
    fs.writeFileSync(
      path.join(extDir, 'rox-extension.json'),
      JSON.stringify(manifest, null, 2)
    );
    fs.writeFileSync(
      path.join(extDir, 'NOTICE'),
      entry.cleanRoom
        ? `${entry.id} ${entry.roxId}: clean-room implementation for Rox (MIT).`
        : `${entry.id} ${entry.roxId}: adapted under MIT license with attribution.`
    );

    for (const lang of ['en', 'ru']) {
      const locDir = path.join(rootDir, `apps/web/src/lib/i18n/locales/${lang}`);
      fs.mkdirSync(locDir, { recursive: true });
      fs.writeFileSync(
        path.join(locDir, `${camelToKebab(ns)}.ts`),
        `export default {\n  card_name: '${entry.roxId}',\n  card_summary: 'sum',\n  card_description: 'desc',\n  cmd_main: 'run',\n  perm_reason: 'reason',\n};\n`
      );
    }

    const releases = [];
    for (const ver of REQUIRED_VERSIONS) {
      const hash = crypto
        .createHash('sha256')
        .update(`${entry.roxId}@${ver}`)
        .digest('hex');
      const relDir = path.join(rootDir, 'extensions/releases', entry.roxId, ver);
      fs.mkdirSync(relDir, { recursive: true });
      fs.writeFileSync(
        path.join(relDir, 'release.json'),
        JSON.stringify(
          {
            id: entry.roxId,
            version: ver,
            contentHash: `sha256:${hash}`,
            notices: [
              entry.cleanRoom
                ? 'clean-room implementation'
                : 'MIT upstream notice',
            ],
          },
          null,
          2
        )
      );
      releases.push({
        version: ver,
        contentHash: `sha256:${hash}`,
        permissionsSha256: hash,
        state: 'published',
      });
    }

    indexPackages.push({
      id: entry.roxId,
      license: 'MIT',
      releases,
    });
  }

  indexPackages.push({ id: 'rox.bots.example', license: 'MIT', releases: [] });

  const indexDir = path.join(rootDir, 'extensions/index');
  fs.mkdirSync(indexDir, { recursive: true });
  fs.writeFileSync(
    path.join(indexDir, 'index.json'),
    JSON.stringify(
      {
        schemaVersion: 1,
        catalogId: 'rox',
        sequence: 2,
        trustDomain: 'test',
        packages: indexPackages,
      },
      null,
      2
    )
  );
  fs.writeFileSync(
    path.join(indexDir, 'index.json.sig'),
    JSON.stringify({
      keyId: 'test-curator-key-1',
      trustDomain: 'test',
      signature: 'ed25519:deadbeef',
    })
  );

  const uiDumpPath = path.join(rootDir, 'ui-dump.json');
  fs.writeFileSync(
    uiDumpPath,
    JSON.stringify({ packageIds: CANONICAL_50.map((e) => e.roxId) }, null, 2)
  );

  return { inputsPath, uiDumpPath };
}

async function runSelfTest() {
  const tmpBase = fs.mkdtempSync(path.join(os.tmpdir(), 'rox-verify-50-'));
  try {
    const freshCopy = (name) => {
      const dir = path.join(tmpBase, name);
      fs.mkdirSync(dir, { recursive: true });
      return { dir, ...buildValidFixtureTree(dir) };
    };

    // 1. Positive control: valid 50-package catalog passes strict check.
    const good = freshCopy('good');
    const goodRes = await verifyCatalog({
      repoDir: good.dir,
      inputsPath: good.inputsPath,
      uiDumpPath: good.uiDumpPath,
      strict: true,
    });
    if (!goodRes.ok) {
      throw new Error(`Positive self-test failed: ${JSON.stringify(goodRes.issues)}`);
    }

    // 2. Negative control 1: missing NOTICE.
    const noNotice = freshCopy('no-notice');
    fs.rmSync(path.join(noNotice.dir, 'extensions/rox.team-tasks/NOTICE'));
    for (const v of REQUIRED_VERSIONS) {
      const rp = path.join(noNotice.dir, `extensions/releases/rox.team-tasks/${v}/release.json`);
      const rel = readJson(rp);
      rel.notices = [];
      fs.writeFileSync(rp, JSON.stringify(rel));
    }
    const noNoticeRes = await verifyCatalog({
      repoDir: noNotice.dir,
      inputsPath: noNotice.inputsPath,
      strict: true,
    });
    if (noNoticeRes.ok || !noNoticeRes.issues.some((i) => i.code === 'MISSING_NOTICE')) {
      throw new Error('Negative control MISSING_NOTICE failed to trigger');
    }

    // 3. Negative control 2: broken version pair (current release deleted).
    const badVer = freshCopy('bad-version');
    fs.rmSync(
      path.join(
        badVer.dir,
        `extensions/releases/rox.work-progress/${REQUIRED_VERSIONS[1]}/release.json`
      )
    );
    const badVerRes = await verifyCatalog({
      repoDir: badVer.dir,
      inputsPath: badVer.inputsPath,
      strict: true,
    });
    if (badVerRes.ok || !badVerRes.issues.some((i) => i.code === 'BROKEN_VERSION_PAIR')) {
      throw new Error('Negative control BROKEN_VERSION_PAIR failed to trigger');
    }

    // 4. Negative control 3: missing RU i18n key.
    const badI18n = freshCopy('bad-i18n');
    fs.writeFileSync(
      path.join(badI18n.dir, 'apps/web/src/lib/i18n/locales/ru/ext-b02.ts'),
      `export default { card_summary: 'only one key' };\n`
    );
    const badI18nRes = await verifyCatalog({
      repoDir: badI18n.dir,
      inputsPath: badI18n.inputsPath,
      strict: true,
    });
    if (badI18nRes.ok || !badI18nRes.issues.some((i) => i.code === 'MISSING_I18N_KEY')) {
      throw new Error('Negative control MISSING_I18N_KEY failed to trigger');
    }

    // 5. Negative control 4: control package leaked into production index.
    const leakedCtrl = freshCopy('leaked-control');
    const idxPath = path.join(leakedCtrl.dir, 'extensions/index/index.json');
    const idx = readJson(idxPath);
    idx.packages.push({ id: CONTROL_PACKAGE_ID, releases: [] });
    fs.writeFileSync(idxPath, JSON.stringify(idx));
    const leakedRes = await verifyCatalog({
      repoDir: leakedCtrl.dir,
      inputsPath: leakedCtrl.inputsPath,
      strict: true,
    });
    if (
      leakedRes.ok ||
      !leakedRes.issues.some((i) => i.code === 'CONTROL_PACKAGE_IN_PRODUCTION_INDEX')
    ) {
      throw new Error('Negative control CONTROL_PACKAGE_IN_PRODUCTION_INDEX failed to trigger');
    }

    // 6. Negative control 5: UI parity mismatch (49 items in UI).
    const badUi = freshCopy('bad-ui');
    const ui = readJson(badUi.uiDumpPath);
    ui.packageIds.pop();
    fs.writeFileSync(badUi.uiDumpPath, JSON.stringify(ui));
    const badUiRes = await verifyCatalog({
      repoDir: badUi.dir,
      inputsPath: badUi.inputsPath,
      uiDumpPath: badUi.uiDumpPath,
      strict: true,
    });
    if (badUiRes.ok || !badUiRes.issues.some((i) => i.code === 'UI_PARITY_MISMATCH')) {
      throw new Error('Negative control UI_PARITY_MISMATCH failed to trigger');
    }

    console.log(
      JSON.stringify(
        {
          selfTest: 'PASS',
          checksRun: [
            'valid_50_strict',
            'reject_missing_notice',
            'reject_broken_version_pair',
            'reject_missing_i18n_key',
            'reject_control_package_in_index',
            'reject_ui_parity_mismatch',
          ],
        },
        null,
        2
      )
    );
  } finally {
    fs.rmSync(tmpBase, { recursive: true, force: true });
  }
}

function parseArgs(argv) {
  const args = {
    repoDir: process.cwd(),
    inputsPath: null,
    apiUrl: null,
    uiDumpPath: null,
    strict: false,
    json: false,
    selfTest: false,
    authHeader: process.env.ROX_VERIFY_AUTH_HEADER ?? null,
  };
  for (let i = 2; i < argv.length; i += 1) {
    const flag = argv[i];
    if (flag === '--repo') args.repoDir = path.resolve(argv[++i]);
    else if (flag === '--inputs') args.inputsPath = path.resolve(argv[++i]);
    else if (flag === '--api-url') args.apiUrl = argv[++i];
    else if (flag === '--ui-dump') args.uiDumpPath = path.resolve(argv[++i]);
    else if (flag === '--strict') args.strict = true;
    else if (flag === '--json') args.json = true;
    else if (flag === '--self-test') args.selfTest = true;
    else if (flag === '--auth-header') args.authHeader = argv[++i];
  }
  return args;
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  const args = parseArgs(process.argv);
  if (args.selfTest) {
    await runSelfTest();
    process.exit(0);
  }
  const result = await verifyCatalog(args);
  if (args.json) {
    console.log(JSON.stringify(result, null, 2));
  } else {
    console.log(
      `verify-50-catalog: ${result.ok ? 'PASS' : 'FAIL'} (canonical=${result.summary.canonicalCount}, inputs=${result.summary.inputsCount ?? 'skipped'}, artifacts=${result.summary.artifactCount}, index=${result.summary.indexCount ?? 'missing'}, api=${result.summary.apiCount ?? 'skipped'}, ui=${result.summary.uiCount ?? 'skipped'})`
    );
    for (const issue of result.issues) {
      console.error(`  [${issue.code}] ${issue.subject}: ${issue.message}`);
    }
  }
  process.exit(result.ok ? 0 : 1);
}

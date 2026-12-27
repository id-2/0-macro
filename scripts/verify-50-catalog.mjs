#!/usr/bin/env node
/**
 * Curator index checker (`scripts/verify-50-catalog.mjs`).
 *
 * A curator check, not a release gate. Verifies every package of the signed
 * curator index, and that the 50 curated IDs (20 BB B01..B20 + 30 DSH
 * D01..D30) are present, across the five projections of `rox-fable-5.2.md`
 * §7, §10, §11. The index may hold more packages (built-in providers); each
 * extra entry is checked like a curated one against its own releases.
 * Projections:
 *   1. Source ledger (`rox-fable-inputs.json`)
 *   2. Built release artifacts & manifests (`extensions/` + `apps/web/src/extensions/`)
 *   3. Signed curator index (`extensions/index/index.json` + `.sig`)
 *   4. Live Catalog API (`GET /extensions/catalog`, optional `--api-url`)
 *   5. UI Marketplace snapshot (`--ui-dump <file.json>`)
 *
 * Rejects:
 * - A missing curated ID in any projection, or API/UI ids that differ from the index
 * - An index whose body or signature does not verify against `extensions/trust/roots.json`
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
const INDEX_CONTEXT = 'rox-extension-index/v1';
/** `manifestVersion` values the extension host accepts. */
const MANIFEST_VERSIONS = ['0.1', '0.2'];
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

/**
 * Why the detached index signature does not verify, or `undefined` when it does.
 * Mirrors `extension_catalog::signature::verify_envelope`: the envelope names
 * this index, its `signedSha256` is the digest of the exact index bytes, and
 * one Ed25519 signature over the context line verifies with an active or
 * retiring key of `extensions/trust/roots.json` for the same catalog and domain.
 */
function indexSignatureProblem(repoDir, indexBytes, index, envelope) {
  if (envelope.schemaVersion !== 1) return 'Signature envelope schemaVersion must be 1';
  if (envelope.context !== INDEX_CONTEXT) {
    return `Signature context must be ${INDEX_CONTEXT}`;
  }
  if (
    envelope.catalogId !== index.catalogId ||
    envelope.sequence !== index.sequence ||
    envelope.trustDomain !== index.trustDomain
  ) {
    return 'Signature envelope catalogId, sequence or trustDomain differs from index.json';
  }
  const digest = crypto.createHash('sha256').update(indexBytes).digest('hex');
  if (envelope.signedSha256 !== digest) {
    return 'index.json changed after signing (body digest differs from signedSha256)';
  }
  const rootsPath = path.join(repoDir, 'extensions/trust/roots.json');
  if (!fs.existsSync(rootsPath)) return 'Missing trust roots extensions/trust/roots.json';
  const keys = readJson(rootsPath).keys ?? [];
  const message = Buffer.from(
    [
      envelope.context,
      envelope.trustDomain,
      envelope.catalogId,
      envelope.sequence,
      envelope.signedSha256,
    ].join('\n')
  );
  const signatures = Array.isArray(envelope.signatures) ? envelope.signatures : [];
  if (signatures.length === 0 || signatures.length > 4) {
    return 'Signature envelope must hold 1 to 4 signatures';
  }
  if (signatures.some((entry) => entry.algorithm !== 'ed25519')) {
    return 'Every signature must use algorithm ed25519';
  }
  const now = Date.now();
  for (const entry of signatures) {
    for (const key of keys) {
      const notBefore = Date.parse(key.notBefore);
      const notAfter = key.notAfter == null ? Infinity : Date.parse(key.notAfter);
      // A malformed date parses to NaN and fails both comparisons: the key is unusable.
      if (
        key.keyId !== entry.keyId ||
        key.catalogId !== envelope.catalogId ||
        key.trustDomain !== envelope.trustDomain ||
        key.algorithm !== 'ed25519' ||
        !['active', 'retiring'].includes(key.status) ||
        !(now >= notBefore) ||
        !(now < notAfter)
      )
        continue;
      const publicKey = crypto.createPublicKey({
        key: {
          kty: 'OKP',
          crv: 'Ed25519',
          x: Buffer.from(key.publicKey, 'base64').toString('base64url'),
        },
        format: 'jwk',
      });
      const signature = Buffer.from(String(entry.signature ?? ''), 'base64');
      if (crypto.verify(null, message, publicKey, signature)) return undefined;
    }
  }
  return 'No signature verifies with a usable key of extensions/trust/roots.json';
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

      if (uniqueShortIds.size !== allShortIds.length) {
        fail(
          'INPUTS_DUPLICATE_ID',
          inputsPath,
          `Duplicate IDs in rox-fable-inputs.json: ${allShortIds.length - uniqueShortIds.size}`
        );
      }
      for (const id of EXPECTED_SHORT_IDS) {
        if (!uniqueShortIds.has(id)) {
          fail('INPUTS_ID_MISSING', id, `Missing ${id} in rox-fable-inputs.json`);
        }
      }
    }
  }

  const indexPath = path.join(repoDir, 'extensions/index/index.json');
  const indexBytes = fs.existsSync(indexPath)
    ? fs.readFileSync(indexPath)
    : undefined;
  const index = indexBytes ? JSON.parse(indexBytes.toString('utf8')) : undefined;
  const indexPackages = Array.isArray(index?.packages) ? index.packages : [];
  // `contentHash` of every indexed release, by package id and version.
  const indexedHashes = new Map();
  for (const pkg of indexPackages) {
    const releases = Array.isArray(pkg.releases) ? pkg.releases : [];
    indexedHashes.set(
      pkg.id,
      new Map(releases.map((r) => [r.version, r.contentHash]))
    );
  }
  // Index packages beyond the curated 50 are checked against their own releases.
  const extraEntries = new Map();
  for (const pkg of indexPackages) {
    if (
      isBotTemplate(pkg.id) ||
      pkg.id === CONTROL_PACKAGE_ID ||
      EXPECTED_ROX_IDS.has(pkg.id)
    )
      continue;
    extraEntries.set(pkg.id, {
      id: pkg.id,
      roxId: pkg.id,
      cleanRoom: false,
      versions: [...indexedHashes.get(pkg.id).keys()],
    });
  }

  // -------------------------------------------------------------------------
  // 2. Built release artifacts, manifests, NOTICE, release records & i18n keys
  // -------------------------------------------------------------------------
  const verifiedArtifactIds = new Set();
  const artifactEntries = [
    ...CANONICAL_50.map((entry) => ({
      ...entry,
      versions: [
        ...new Set([
          ...REQUIRED_VERSIONS,
          ...(indexedHashes.get(entry.roxId)?.keys() ?? []),
        ]),
      ],
    })),
    ...extraEntries.values(),
  ];
  for (const entry of artifactEntries) {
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
    if (!MANIFEST_VERSIONS.includes(manifest.manifestVersion)) {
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

    let versionPairOk = entry.versions.length > 0;
    if (!versionPairOk) {
      fail('RELEASE_MISSING', entry.roxId, `Index entry ${entry.roxId} has no release`);
    }
    for (const ver of entry.versions) {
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
          `Missing release record ${relPath} (${entry.versions.join(' & ')} are required)`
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
      const indexed = indexedHashes.get(entry.roxId);
      if (indexed?.has(ver) && indexed.get(ver) !== rel.contentHash) {
        fail(
          'CONTENT_HASH_MISMATCH',
          entry.roxId,
          `Index contentHash of ${entry.roxId}@${ver} differs from ${relPath}`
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
  // Catalog ids the API and UI projections must match: the index, else the curated 50.
  let catalogIds = EXPECTED_ROX_IDS;
  if (!index) {
    fail('INDEX_MISSING', indexPath, 'Curator index.json does not exist');
  } else {
    const indexIds = new Set();

    for (const pkg of indexPackages) {
      if (isBotTemplate(pkg.id)) continue;
      if (pkg.id === CONTROL_PACKAGE_ID) {
        fail(
          'CONTROL_PACKAGE_IN_PRODUCTION_INDEX',
          CONTROL_PACKAGE_ID,
          'Control test package rox.control-package MUST NOT appear in the catalog index'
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
      if (versions.size !== releases.length) {
        fail('INDEX_DUPLICATE_VERSION', pkg.id, `Duplicate release version for ${pkg.id} in index.json`);
      }
      // The update/rollback pair is a rule of the curated 50 only.
      const requiredVersions = EXPECTED_ROX_IDS.has(pkg.id) ? REQUIRED_VERSIONS : [];
      for (const reqVer of requiredVersions) {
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
    catalogIds = indexIds;

    for (const expectedId of EXPECTED_ROX_IDS) {
      if (!indexIds.has(expectedId)) {
        fail('INDEX_ID_MISSING', expectedId, `Missing ${expectedId} in index.json`);
      }
    }

    // The detached signature covers every entry: an edited entry changes the body digest.
    const sigPath = `${indexPath}.sig`;
    if (!fs.existsSync(sigPath)) {
      fail('INDEX_SIGNATURE_MISSING', sigPath, 'Missing detached signature index.json.sig');
    } else {
      const problem = indexSignatureProblem(
        repoDir,
        indexBytes,
        index,
        readJson(sigPath)
      );
      if (problem) fail('INDEX_SIGNATURE_INVALID', sigPath, problem);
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
      if (apiIds.size !== catalogIds.size || payload.total !== items.length) {
        fail(
          'API_PARITY_MISMATCH',
          apiUrl,
          `API catalog expected ${catalogIds.size} unique extension IDs and total=${items.length}, got unique=${apiIds.size}, total=${payload.total}`
        );
      }
      for (const expectedId of catalogIds) {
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
      if (uiIds.size !== catalogIds.size) {
        fail(
          'UI_PARITY_MISMATCH',
          uiDumpPath,
          `UI catalog expected ${catalogIds.size} unique packages, got ${uiIds.size}`
        );
      }
      for (const expectedId of catalogIds) {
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
// Built-in self-test with positive fixtures + negative controls
// ---------------------------------------------------------------------------

/** Signs `extensions/index/index.json` of `rootDir` with `privateKey`, as the curator CLI does. */
function signFixtureIndex(rootDir, privateKey, keyId) {
  const indexPath = path.join(rootDir, 'extensions/index/index.json');
  const index = readJson(indexPath);
  const signedSha256 = crypto
    .createHash('sha256')
    .update(fs.readFileSync(indexPath))
    .digest('hex');
  const message = [
    INDEX_CONTEXT,
    index.trustDomain,
    index.catalogId,
    index.sequence,
    signedSha256,
  ].join('\n');
  fs.writeFileSync(
    `${indexPath}.sig`,
    JSON.stringify({
      catalogId: index.catalogId,
      context: INDEX_CONTEXT,
      schemaVersion: 1,
      sequence: index.sequence,
      signatures: [
        {
          algorithm: 'ed25519',
          keyId,
          signature: crypto
            .sign(null, Buffer.from(message), privateKey)
            .toString('base64'),
        },
      ],
      signedSha256,
      trustDomain: index.trustDomain,
    })
  );
}

/** A fixture tree: the curated 50 plus `extraIds` built-in packages, signed by a trusted key. */
function buildValidFixtureTree(rootDir, extraIds = []) {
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
  const entries = [
    ...CANONICAL_50.map((entry) => ({ ...entry, versions: REQUIRED_VERSIONS })),
    ...extraIds.map((roxId, i) => ({
      id: `X${String(i + 1).padStart(2, '0')}`,
      roxId,
      cleanRoom: false,
      versions: ['0.1.0'],
    })),
  ];
  for (const entry of entries) {
    const ns = `ext${entry.id}`;
    const extDir = path.join(rootDir, 'extensions', entry.roxId);
    fs.mkdirSync(extDir, { recursive: true });

    const manifest = {
      // Built-in providers use the newer manifest format.
      manifestVersion: entry.id.startsWith('X') ? '0.2' : '0.1',
      id: entry.roxId,
      publisher: { id: 'rox', name: 'Rox' },
      version: entry.versions.at(-1),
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
    for (const ver of entry.versions) {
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
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
  const rawPublicKey = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url');
  const keyId = crypto.createHash('sha256').update(rawPublicKey).digest('hex').slice(0, 16);
  const trustDir = path.join(rootDir, 'extensions/trust');
  fs.mkdirSync(trustDir, { recursive: true });
  fs.writeFileSync(
    path.join(trustDir, 'roots.json'),
    JSON.stringify({
      keys: [
        {
          algorithm: 'ed25519',
          catalogId: 'rox',
          keyId,
          notBefore: '2026-01-01T00:00:00Z',
          publicKey: rawPublicKey.toString('base64'),
          status: 'active',
          trustDomain: 'test',
        },
      ],
      schemaVersion: 1,
    })
  );
  signFixtureIndex(rootDir, privateKey, keyId);

  const uiDumpPath = path.join(rootDir, 'ui-dump.json');
  fs.writeFileSync(
    uiDumpPath,
    JSON.stringify({ packageIds: entries.map((e) => e.roxId) }, null, 2)
  );

  return { inputsPath, uiDumpPath, keyId };
}

async function runSelfTest() {
  const tmpBase = fs.mkdtempSync(path.join(os.tmpdir(), 'rox-verify-50-'));
  try {
    const freshCopy = (name, extraIds) => {
      const dir = path.join(tmpBase, name);
      fs.mkdirSync(dir, { recursive: true });
      return { dir, ...buildValidFixtureTree(dir, extraIds) };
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

    // Positive control: a 51st built-in package whose entry verifies passes, in every projection.
    const extended = freshCopy('extended', ['rox.open-design']);
    const extendedRes = await verifyCatalog({
      repoDir: extended.dir,
      inputsPath: extended.inputsPath,
      uiDumpPath: extended.uiDumpPath,
      strict: true,
    });
    if (!extendedRes.ok || extendedRes.summary.indexCount !== 51) {
      throw new Error(
        `Positive 51-package self-test failed: ${JSON.stringify(extendedRes.issues)}`
      );
    }

    // Negative controls: an unsigned, tampered or foreign-signed 51-package index fails.
    const unsigned = freshCopy('unsigned', ['rox.open-design']);
    fs.rmSync(path.join(unsigned.dir, 'extensions/index/index.json.sig'));
    const unsignedRes = await verifyCatalog({ repoDir: unsigned.dir });
    if (unsignedRes.ok || !unsignedRes.issues.some((i) => i.code === 'INDEX_SIGNATURE_MISSING')) {
      throw new Error('Negative control INDEX_SIGNATURE_MISSING failed to trigger');
    }

    const tampered = freshCopy('tampered', ['rox.open-design']);
    const tamperedPath = path.join(tampered.dir, 'extensions/index/index.json');
    const tamperedIndex = readJson(tamperedPath);
    tamperedIndex.packages.find((p) => p.id === 'rox.open-design').releases[0].contentHash =
      `sha256:${'1'.repeat(64)}`;
    fs.writeFileSync(tamperedPath, JSON.stringify(tamperedIndex, null, 2));
    const tamperedRes = await verifyCatalog({ repoDir: tampered.dir, strict: true });
    if (tamperedRes.ok || !tamperedRes.issues.some((i) => i.code === 'INDEX_SIGNATURE_INVALID')) {
      throw new Error('Negative control tampered entry failed to trigger INDEX_SIGNATURE_INVALID');
    }

    // An index entry whose release record disagrees with the signed hash fails.
    const drifted = freshCopy('drifted', ['rox.open-design']);
    const driftedPath = path.join(
      drifted.dir,
      'extensions/releases/rox.open-design/0.1.0/release.json'
    );
    const driftedRelease = readJson(driftedPath);
    driftedRelease.contentHash = `sha256:${'2'.repeat(64)}`;
    fs.writeFileSync(driftedPath, JSON.stringify(driftedRelease));
    const driftedRes = await verifyCatalog({ repoDir: drifted.dir, strict: true });
    if (driftedRes.ok || !driftedRes.issues.some((i) => i.code === 'CONTENT_HASH_MISMATCH')) {
      throw new Error('Negative control CONTENT_HASH_MISMATCH failed to trigger');
    }

    const foreign = freshCopy('foreign-key', ['rox.open-design']);
    signFixtureIndex(
      foreign.dir,
      crypto.generateKeyPairSync('ed25519').privateKey,
      foreign.keyId
    );
    const foreignRes = await verifyCatalog({ repoDir: foreign.dir, strict: true });
    if (foreignRes.ok || !foreignRes.issues.some((i) => i.code === 'INDEX_SIGNATURE_INVALID')) {
      throw new Error('Negative control untrusted signature failed to trigger INDEX_SIGNATURE_INVALID');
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
            'valid_51_with_built_in_strict',
            'reject_unsigned_index',
            'reject_tampered_entry',
            'reject_release_hash_drift',
            'reject_untrusted_signature',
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

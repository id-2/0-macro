/**
 * Audits Russian (`ru`) localization completeness and quality across `apps/web`.
 *
 *   bun run i18n:audit:ru          human-readable summary
 *   bun run i18n:audit:ru --strict exits 1 if `ru` has missing/stale/mismatched keys
 */
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { PluralMessage } from '../src/lib/i18n/dictionary';
import en from '../src/lib/i18n/locales/en';
import ru from '../src/lib/i18n/locales/ru';

type Message = string | PluralMessage;

const WEB_SRC = fileURLToPath(new URL('../src', import.meta.url));
const SOURCES_PATH = fileURLToPath(
  new URL('../src/lib/i18n/locales/translated-from.json', import.meta.url)
);
const PLACEHOLDER = /\{\{\s*(\w+)\s*\}\}/g;
const PLURAL_TERNARY = /===\s*1\s*\?\s*['"][^'"]+['"]\s*:\s*['"][^'"]+['"]/;
const HARDCODED_EN_LOCALE =
  /\b(?:Intl\.|toLocale|DateTimeFormat|RelativeTimeFormat|NumberFormat|ListFormat|DisplayNames|Collator)\b.*['"]en(?:-US|-GB)?['"]/;
const DIRECT_CYRILLIC = /[А-Яа-яЁё]{3,}/;

function texts(message: Message): string[] {
  return typeof message === 'string'
    ? [message]
    : Object.values(message).filter((t): t is string => t !== undefined);
}

function hash(message: Message): string {
  const text =
    typeof message === 'string'
      ? message
      : JSON.stringify(Object.entries(message).sort());
  return createHash('sha256').update(text).digest('hex').slice(0, 10);
}

function placeholders(message: Message): string {
  return [
    ...new Set(
      texts(message).flatMap((text) =>
        [...text.matchAll(PLACEHOLDER)].map((m) => m[1])
      )
    ),
  ]
    .sort()
    .join();
}

function walkSource(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir)) {
    if (
      entry === 'node_modules' ||
      entry === 'generated' ||
      entry === 'locales' ||
      entry === '__mocks__'
    ) {
      continue;
    }
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) {
      walkSource(full, out);
    } else if (
      /\.(tsx|ts)$/.test(entry) &&
      !/\.(test|spec|stories|d)\.(tsx|ts)$/.test(entry)
    ) {
      out.push(full);
    }
  }
  return out;
}

const sources = JSON.parse(readFileSync(SOURCES_PATH, 'utf8')) as {
  english: Record<string, string>;
  exceptions: Record<string, Record<string, string>>;
};

let totalKeys = 0;
let translated = 0;
const missing: string[] = [];
const stale: string[] = [];
const placeholderMismatches: string[] = [];
const pluralDefects: string[] = [];
const threeDots: string[] = [];
const legacyBrand: string[] = [];
const legacyTerms: string[] = [];

const ruDict = ru as Record<string, Record<string, Message> | undefined>;
const enDict = en as Record<string, Record<string, Message>>;

for (const [ns, msgs] of Object.entries(enDict)) {
  const ruNs = ruDict[ns] ?? {};
  for (const [key, enVal] of Object.entries(msgs)) {
    totalKeys++;
    const fullKey = `${ns}.${key}`;
    const ruVal = ruNs[key];
    if (ruVal === undefined || !texts(ruVal).some((t) => t.trim())) {
      missing.push(fullKey);
      continue;
    }
    translated++;
    const rec = sources.exceptions.ru?.[fullKey] ?? sources.english[fullKey];
    if (rec !== hash(enVal)) stale.push(fullKey);
    if (placeholders(ruVal) !== placeholders(enVal)) {
      placeholderMismatches.push(fullKey);
    }
    if (typeof enVal === 'object') {
      const missingCats = ['one', 'few', 'many', 'other'].filter(
        (cat) => !(cat in (ruVal as PluralMessage))
      );
      if (missingCats.length > 0) pluralDefects.push(fullKey);
    }
    for (const rt of texts(ruVal)) {
      if (/\.\.\./.test(rt)) threeDots.push(fullKey);
      if (/\bMacro\b|Макро/.test(rt)) legacyBrand.push(fullKey);
      if (/рутин|бронирован/i.test(rt)) legacyTerms.push(fullKey);
    }
  }
}

let binaryPluralTernaries = 0;
let hardcodedEnLocales = 0;
let directCyrillicTsx = 0;
for (const file of walkSource(WEB_SRC)) {
  const rel = relative(WEB_SRC, file);
  const content = readFileSync(file, 'utf8');
  const lines = content.split('\n');
  let hasCyrillic = false;
  for (const line of lines) {
    if (PLURAL_TERNARY.test(line)) binaryPluralTernaries++;
    if (HARDCODED_EN_LOCALE.test(line)) hardcodedEnLocales++;
    if (
      file.endsWith('.tsx') &&
      !rel.startsWith('extensions/rox.russian-glossary/') &&
      DIRECT_CYRILLIC.test(line)
    ) {
      hasCyrillic = true;
    }
  }
  if (hasCyrillic) directCyrillicTsx++;
}

const strict = process.argv.includes('--strict');
const pct = ((translated / totalKeys) * 100).toFixed(2);
console.log(
  JSON.stringify(
    {
      dictionary: {
        totalKeys,
        translated,
        missing: missing.length,
        coveragePct: `${pct}%`,
        stale: stale.length,
        placeholderMismatches: placeholderMismatches.length,
        pluralDefects: pluralDefects.length,
        threeDots: threeDots.length,
        legacyBrand: legacyBrand.length,
        legacyTerms: legacyTerms.length,
      },
      codebase: {
        binaryPluralTernaries,
        hardcodedEnLocales,
        directCyrillicTsxFiles: directCyrillicTsx,
      },
    },
    null,
    2
  )
);

if (
  strict &&
  (missing.length > 0 ||
    stale.length > 0 ||
    placeholderMismatches.length > 0 ||
    pluralDefects.length > 0)
) {
  process.exit(1);
}

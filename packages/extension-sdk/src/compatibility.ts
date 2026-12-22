// The extension-API compatibility rule, the same as `check_api_fit` in
// crates/extensions/extension_manifest. Both run every case of
// crates/extensions/extension_manifest/fixtures/compatibility-cases.json.
// The constants equal the generated surface catalog; a test holds them to it.

import type { Compatibility, ProblemCode } from './generated/manifest';

/**
 * The SDK version this package implements. A manifest's `compatibility.sdk` must contain it.
 * A new host feature is an additive bump inside 0.2, so every release pinned `below 0.3.0`
 * stays compatible; the feature itself is announced in `HOST_FEATURES`.
 */
export const SDK_VERSION = '0.2.4';

/**
 * The newest manifest format the host reads, versioned apart from the SDK. A manifest without
 * `compatibility.manifestFormat` is format 1, the format of `manifestVersion` 0.1 and 0.2.
 */
export const MANIFEST_FORMAT = 1;

/** The host features the host provides. A release names the ones it needs in `compatibility.requires`. */
export const HOST_FEATURES: readonly string[] = [
  'documentProvider',
  'taskRuns',
  'documentCreate',
];

/** The extension API a host offers: the SDK it implements and the features it provides. */
export interface HostApi {
  sdk: string;
  features: readonly string[];
}

/** This host: `SDK_VERSION` and `HOST_FEATURES`. */
export const CURRENT_HOST_API: HostApi = {
  sdk: SDK_VERSION,
  features: HOST_FEATURES,
};

/** One refusal, with the code and place the Rust validator reports. */
export interface CompatibilityProblem {
  code: Extract<
    ProblemCode,
    'schema_invalid' | 'capability_unavailable' | 'sdk_too_old' | 'sdk_too_new'
  >;
  place: string;
  detail: string;
}

/**
 * Every reason `host` refuses a release, in this order: `schema_invalid` for a manifest format
 * it does not read, `capability_unavailable` for each required feature it lacks (an unknown
 * name included), then `sdk_too_old` or `sdk_too_new`. An empty list means compatible. A bound
 * that is not an exact version is `schema_invalid`, as the Rust decoder reports it.
 */
export function checkCompatibility(
  compatibility: Pick<Compatibility, 'sdk' | 'manifestFormat' | 'requires'>,
  host: HostApi = CURRENT_HOST_API
): CompatibilityProblem[] {
  const problems: CompatibilityProblem[] = [];
  const format = compatibility.manifestFormat ?? 1;
  if (!Number.isInteger(format) || format < 1 || format > MANIFEST_FORMAT) {
    problems.push({
      code: 'schema_invalid',
      place: 'compatibility.manifestFormat',
      detail: `should be a manifest format from 1 to ${MANIFEST_FORMAT}, the ones this host reads`,
    });
  }
  (compatibility.requires ?? []).forEach((feature, index) => {
    if (!host.features.includes(feature)) {
      problems.push({
        code: 'capability_unavailable',
        place: `compatibility.requires[${index}]`,
        detail: 'needs a host feature this host does not provide',
      });
    }
  });
  if (!isExactVersion(host.sdk)) {
    throw new RangeError('host.sdk should be an exact version such as 0.2.1');
  }
  const { min, below } = compatibility.sdk;
  const malformed = (['min', 'below'] as const).filter(
    (side) => !isExactVersion(compatibility.sdk[side])
  );
  for (const side of malformed) {
    problems.push({
      code: 'schema_invalid',
      place: `compatibility.sdk.${side}`,
      detail: 'should be an exact version such as 0.1.0, never a range',
    });
  }
  if (malformed.length > 0) return problems;
  if (compareVersions(host.sdk, min) < 0) {
    problems.push({
      code: 'sdk_too_old',
      place: 'compatibility.sdk.min',
      detail: `needs SDK ${min} or later; the host has ${host.sdk}`,
    });
  } else if (compareVersions(host.sdk, below) >= 0) {
    problems.push({
      code: 'sdk_too_new',
      place: 'compatibility.sdk.below',
      detail: `needs an SDK below ${below}; the host has ${host.sdk}`,
    });
  }
  return problems;
}

/** An exact semantic version without build metadata, as `SemVer::parse` accepts it. */
function isExactVersion(version: string): boolean {
  return (
    EXACT_VERSION.test(version) &&
    splitVersion(version)[0].every((part) => BigInt(part) <= MAX_VERSION_PART)
  );
}

/** Rust holds each of major, minor and patch in a `u64`. */
const MAX_VERSION_PART = 2n ** 64n - 1n;
const EXACT_VERSION =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*)?$/;

/** Semantic-version precedence of two exact versions such as `0.2.1` or `1.0.0-beta.1`. */
function compareVersions(left: string, right: string): number {
  const [leftCore, leftPre] = splitVersion(left);
  const [rightCore, rightPre] = splitVersion(right);
  for (let index = 0; index < 3; index += 1) {
    const order = compareNumbers(
      leftCore[index] ?? '0',
      rightCore[index] ?? '0'
    );
    if (order !== 0) return order;
  }
  // A version without a pre-release ranks above every pre-release of it.
  if (leftPre.length === 0 || rightPre.length === 0)
    return rightPre.length - leftPre.length;
  for (
    let index = 0;
    index < Math.min(leftPre.length, rightPre.length);
    index += 1
  ) {
    const order = compareIdentifiers(
      leftPre[index] ?? '',
      rightPre[index] ?? ''
    );
    if (order !== 0) return order;
  }
  return leftPre.length - rightPre.length;
}

function splitVersion(version: string): [string[], string[]] {
  const dash = version.indexOf('-');
  const core = dash < 0 ? version : version.slice(0, dash);
  return [core.split('.'), dash < 0 ? [] : version.slice(dash + 1).split('.')];
}

const NUMERIC = /^[0-9]+$/;

function compareIdentifiers(left: string, right: string): number {
  const leftNumeric = NUMERIC.test(left);
  const rightNumeric = NUMERIC.test(right);
  if (leftNumeric && rightNumeric) return compareNumbers(left, right);
  if (leftNumeric !== rightNumeric) return leftNumeric ? -1 : 1;
  return left < right ? -1 : left > right ? 1 : 0;
}

function compareNumbers(left: string, right: string): number {
  const difference = BigInt(left) - BigInt(right);
  return difference < 0n ? -1 : difference > 0n ? 1 : 0;
}

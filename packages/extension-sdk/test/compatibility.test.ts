import { describe, expect, test } from 'bun:test';
import table from '../../../crates/extensions/extension_manifest/fixtures/compatibility-cases.json';
import index from '../../../extensions/index/index.json';
import {
  CURRENT_HOST_API,
  checkCompatibility,
  HOST_FEATURES,
  type HostApi,
  MANIFEST_FORMAT,
  SDK_VERSION,
} from '../src/index';

describe('checkCompatibility', () => {
  test('the host constants equal the ones the Rust build declares', () => {
    expect({
      sdk: SDK_VERSION,
      manifestFormat: MANIFEST_FORMAT,
      features: HOST_FEATURES,
    }).toEqual(table.thisHost);
  });

  test('a bound that is not an exact version is schema_invalid, never compared', () => {
    // The Rust test checks `SemVer::parse` rejects each of them.
    for (const malformed of table.malformedVersions) {
      for (const [side, sdk] of [
        ['min', { min: malformed, below: '0.3.0' }],
        ['below', { min: '0.2.0', below: malformed }],
      ] as const) {
        const found = checkCompatibility({ sdk }).map(
          ({ code, place }) => `${code} ${place}`
        );
        expect({ malformed, found }).toEqual({
          malformed,
          found: [`schema_invalid compatibility.sdk.${side}`],
        });
      }
    }
    expect(() =>
      checkCompatibility(
        { sdk: { min: '0.2.0', below: '0.3.0' } },
        { sdk: '0.2', features: [] }
      )
    ).toThrow(RangeError);
  });

  // The Rust validator runs the same table (`the_shared_compatibility_table_holds`).
  for (const testCase of table.cases) {
    test(testCase.name, () => {
      const found = checkCompatibility(
        testCase.compatibility,
        testCase.host
      ).map(({ code, place }) => ({
        code,
        place,
      }));
      expect(found).toEqual(testCase.problems);
    });
  }

  test('the newest release of every catalog extension stays compatible on a host with document providers', () => {
    const documentsHost: HostApi = {
      ...CURRENT_HOST_API,
      features: [...CURRENT_HOST_API.features, 'documentProvider'],
    };
    const extensions = index.packages.filter(
      (entry) => !entry.id.startsWith('rox.bots.')
    );
    expect(extensions).toHaveLength(97);
    for (const entry of extensions) {
      const newest = entry.releases
        .filter((release) => release.state === 'published')
        .sort((left, right) =>
          right.version.localeCompare(left.version, 'en', { numeric: true })
        )[0];
      for (const host of [CURRENT_HOST_API, documentsHost]) {
        expect({
          id: entry.id,
          problems: checkCompatibility(newest!.compatibility, host),
        }).toEqual({
          id: entry.id,
          problems: [],
        });
      }
    }
  });
});

<<<<<<< HEAD
import {
  enableAsanaImport,
  enableAttioImport,
  enableClickupImport,
  enableGoogleDriveImport,
} from '@core/constant/featureFlags';
||||||| 969dd62ca1
import {
  enableAttioImport,
  enableGoogleDriveImport,
} from '@core/constant/featureFlags';
=======
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
import { describe, expect, it } from 'vitest';
import { agentImportHandoff } from './agent-handoff';
import {
  type FlagOn,
  IMPORT_CATEGORIES,
  importSourceFor,
  offeredCategory,
  servedProviders,
} from './catalog';

const crm = IMPORT_CATEGORIES.crm;
const flagged = {
  ...crm,
  providers: crm.providers.map((provider) =>
    provider.appSlug === 'hubspot'
      ? {
          ...provider,
<<<<<<< HEAD
          flag: {
            key: 'enable-example-import',
            override: undefined,
            fallback: false,
          },
||||||| 969dd62ca1
          flag: { key: 'enable-example-import', override: undefined },
=======
          flag: { key: 'enable-asana-import' as const },
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        }
      : provider
  ),
};
const off: FlagOn = () => false;
const on: FlagOn = () => true;
const slugs = (config: typeof crm, flagOn: FlagOn) =>
  offeredCategory(config, flagOn).providers.map((provider) => provider.appSlug);
const files = IMPORT_CATEGORIES.files;
const drive = (flagOn: FlagOn) =>
  offeredCategory(files, flagOn).providers.find(
    (provider) => provider.appSlug === 'google'
  )!;

describe('offered import providers', () => {
  it('offers every row that waits on no flag', () => {
    for (const config of Object.values(IMPORT_CATEGORIES)) {
      expect(slugs(config, off)).toEqual(
        config.providers
          .filter((provider) => !provider.flag)
          .map((provider) => provider.appSlug)
      );
    }
  });

  it('hides a flagged row while its flag is off and offers it once on', () => {
    expect(slugs(flagged, off)).not.toContain('hubspot');
    expect(slugs(flagged, on)).toContain('hubspot');
    expect(slugs(flagged, off)).toContain('salesforce_rest_api');
  });

  it('keeps Asana an agent-led import until its ledger flag is on', () => {
    const asana = (flagOn: FlagOn) =>
      offeredCategory(IMPORT_CATEGORIES.tasks, flagOn).providers.find(
        (provider) => provider.appSlug === 'asana'
      );
    expect(asana(off)?.ledger).toBeUndefined();
    expect(asana((flag) => flag.key === enableAsanaImport.key)?.ledger).toBe(
      'asana'
    );
  });

  it('keeps ClickUp behind enable-clickup-import, recorded under its ledger', () => {
    const clickup = IMPORT_CATEGORIES.tasks.providers.find(
      (provider) => provider.appSlug === 'clickup'
    );
    expect(clickup?.ledger).toBe('clickup');
    expect(clickup?.flag?.key).toBe(enableClickupImport.key);
    expect(slugs(IMPORT_CATEGORIES.tasks, off)).not.toContain('clickup');
    expect(slugs(IMPORT_CATEGORIES.tasks, on)).toContain('clickup');
  });

  it('offers Google Drive as the agent-led import while its flag is off', () => {
    const agentLed = drive(off);
    expect(agentLed.ledger).toBeUndefined();
    const handoff = agentImportHandoff(files, agentLed);
    expect(handoff.input).toBe(
      'Import my most recent documents and files from Google Drive into my Drive.'
    );
    expect(handoff.instructions).not.toContain('ImportFromGoogleDrive');
    expect(handoff.instructions).not.toContain('CreateImportEntity');
  });

  it("runs Macro's Drive importer once its flag is on", () => {
    const reviewed = drive(
      (flag) => flag.key === enableGoogleDriveImport.key
    );
    expect(reviewed.ledger).toBe('google_drive');
    const handoff = agentImportHandoff(files, reviewed);
    expect(handoff.input).toBe('Import my Google Drive into Rox.');
    expect(handoff.instructions).toContain('ImportFromGoogleDrive');
  });

  it('hides Attio while its rollout flag is off', () => {
    const attio = crm.providers.find(
      (provider) => provider.appSlug === 'attio'
    );
    expect(attio?.flag?.key).toBe(enableAttioImport.key);

    expect(slugs(crm, off)).not.toContain('attio');
    expect(slugs(crm, () => true)).toContain('attio');
    expect(importSourceFor('attio', off)).toBeUndefined();
    expect(importSourceFor('attio', () => true)?.provider.name).toBe('Attio');
    expect(importSourceFor('hubspot', off)?.provider.name).toBe('HubSpot');
  });
});

describe('providers the connectors catalog serves', () => {
  const catalogOf = (slugs: readonly string[]) => ({
    loaded: true,
    available: (appSlug: string) => slugs.includes(appSlug),
  });
  const allFileApps = files.providers.map((provider) => provider.appSlug);
  const withoutMicrosoft = allFileApps.filter((slug) => slug !== 'microsoft');
  const served = (
    catalog: Parameters<typeof servedProviders>[1],
    importable: ReadonlySet<string> = new Set()
  ) =>
    servedProviders(files.providers, catalog, importable).map(
      (provider) => provider.name
    );

  it('hides OneDrive while the catalog does not offer microsoft', () => {
    expect(served(catalogOf(withoutMicrosoft))).not.toContain('OneDrive');
    expect(served(catalogOf(withoutMicrosoft))).toContain('Google Drive');
  });

  it('shows OneDrive once the catalog offers microsoft', () => {
    expect(served(catalogOf(allFileApps))).toContain('OneDrive');
  });

  it('keeps a row the user already holds an importable connection to', () => {
    expect(
      served(catalogOf(withoutMicrosoft), new Set(['microsoft']))
    ).toContain('OneDrive');
  });

  it('keeps every row until the catalog has loaded', () => {
    expect(served({ loaded: false, available: () => false })).toEqual(
      files.providers.map((provider) => provider.name)
    );
  });
});

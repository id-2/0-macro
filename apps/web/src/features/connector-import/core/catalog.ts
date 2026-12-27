import { t } from '@app/lib/i18n';
import { displayName } from '@core/constant/brand';
import {
  enableAsanaImport,
  enableAttioImport,
  enableClickupImport,
  enableGoogleDriveImport,
  type RemoteFlag,
} from '@core/constant/featureFlags';
import IconAirtable from '@icon/import/airtable.svg';
import IconAsana from '@icon/import/asana.svg';
import IconBox from '@icon/import/box.svg';
import { ClickUpIcon } from '@icon/import/clickup-icon';
import IconClose from '@icon/import/close.svg';
import IconConfluence from '@icon/import/confluence.svg';
import IconDropbox from '@icon/import/dropbox.svg';
import IconGoogleDrive from '@icon/import/google-drive.svg';
import IconHubSpot from '@icon/import/hubspot.svg';
import IconJira from '@icon/import/jira.svg';
import IconMonday from '@icon/import/monday.svg';
import IconNotion from '@icon/import/notion.svg';
import IconOneDrive from '@icon/import/onedrive.svg';
import IconSalesforce from '@icon/import/salesforce.svg';
import IconTrello from '@icon/import/trello.svg';
import IconGithub from '@icon/mcp-github.svg';
import IconLinear from '@icon/mcp-linear.svg';
import IconSlack from '@icon/slack-color.svg';
import IconAddressBook from '@icon/system/regular/address-book.svg';
import type {
  ImportCategory,
  ImportCategoryConfig,
  ImportIcon,
  ImportProvider,
} from './providers';

// Order is promotion order: the sidebar card shows these left to right and
// its copy names the first few. Sources with an import ledger lead.
// Each pitch fills one line and most of a second at the default sidebar width.
export const IMPORT_CATEGORIES: Record<ImportCategory, ImportCategoryConfig> = {
  files: {
    category: 'files',
    headline: 'Import files into Drive',
    pitch:
      'Your native documents and files live in Drive. Import copies from Notion, Google Drive, Dropbox, and more.',
    action: 'Import files',
    dialogDescription:
      'Connect an app, then pick what to bring into your Drive with the agent.',
    items: 'documents and files',
    destination: 'my Drive',
    providers: [
      {
        appSlug: 'notion',
        name: 'Notion',
        detail: 'Pages and wikis',
        icon: IconNotion as ImportIcon,
        ledger: 'notion',
      },
      {
        appSlug: 'google_drive',
        name: 'Google Drive',
        detail: 'Import docs, PDFs, and files',
        icon: IconGoogleDrive as ImportIcon,
        ledger: 'google_drive',
        ledgerFlag: enableGoogleDriveImport,
      },
      {
        appSlug: 'dropbox',
        name: 'Dropbox',
        detail: 'Files and folders',
        icon: IconDropbox as ImportIcon,
      },
      {
        appSlug: 'microsoft_onedrive',
        name: 'OneDrive',
        detail: 'Files and folders',
        icon: IconOneDrive as ImportIcon,
      },
      {
        appSlug: 'box',
        name: 'Box',
        detail: 'Files and folders',
        icon: IconBox as ImportIcon,
      },
      {
        appSlug: 'confluence',
        name: 'Confluence',
        detail: 'Spaces and pages',
        icon: IconConfluence as ImportIcon,
      },
    ],
  },
  tasks: {
    category: 'tasks',
    headline: `Bring your tasks to ${displayName}`,
    pitch:
      'Import issues and tasks from Linear, Jira, Asana, GitHub, and more.',
    action: 'Import tasks',
    dialogDescription:
      'Connect an app, then pick which tasks to bring over with the agent.',
    items: 'issues and tasks',
    destination: `${displayName} tasks`,
    providers: [
      {
        appSlug: 'linear',
        name: 'Linear',
        detail: 'Issues',
        icon: IconLinear as ImportIcon,
        ledger: 'linear',
      },
      {
        appSlug: 'jira',
        name: 'Jira',
        detail: 'Issues',
        icon: IconJira as ImportIcon,
        ledger: 'jira',
      },
      {
        appSlug: 'asana',
        name: 'Asana',
        detail: 'Tasks',
        icon: IconAsana as ImportIcon,
        ledger: 'asana',
        ledgerFlag: enableAsanaImport,
      },
      {
        appSlug: 'clickup',
        name: 'ClickUp',
        detail: 'Tasks',
        icon: ClickUpIcon,
        ledger: 'clickup',
        flag: enableClickupImport,
      },
      {
        appSlug: 'github',
        name: 'GitHub',
        detail: 'Issues',
        icon: IconGithub as ImportIcon,
        // Connects through the Macro GitHub account link.
      },
      {
        appSlug: 'trello',
        name: 'Trello',
        detail: 'Cards',
        icon: IconTrello as ImportIcon,
      },
      {
        appSlug: 'monday',
        name: 'monday.com',
        detail: 'Items',
        icon: IconMonday as ImportIcon,
      },
    ],
  },
  crm: {
    category: 'crm',
    get headline() {
      return t('crmExtra.importHeadline', { name: displayName });
    },
    get pitch() {
      return t('crmExtra.importPitch');
    },
    get action() {
      return t('crmExtra.importAction');
    },
    get dialogDescription() {
      return t('crmExtra.importDialog');
    },
    get items() {
      return t('crmExtra.importItems');
    },
    get destination() {
      return t('crmExtra.importDestination', { name: displayName });
    },
    providers: [
      {
        appSlug: 'hubspot',
        name: 'HubSpot',
        get detail() {
          return t('crmExtra.importHubspot');
        },
        ledger: 'hubspot',
        icon: IconHubSpot as ImportIcon,
      },
      {
        appSlug: 'attio',
        name: 'Attio',
        get detail() {
          return t('crmExtra.importAttio');
        },
        ledger: 'attio',
        // Off until the REST reader is proved against a real Attio workspace.
        flag: enableAttioImport,
        // No Attio logo in the icon set yet: Macro's address-book glyph.
        icon: IconAddressBook as ImportIcon,
      },
      {
        appSlug: 'salesforce_rest_api',
        name: 'Salesforce',
        get detail() {
          return t('crmExtra.importSalesforce');
        },
        icon: IconSalesforce as ImportIcon,
      },
      {
        appSlug: 'close',
        name: 'Close',
        get detail() {
          return t('crmExtra.importClose');
        },
        icon: IconClose as ImportIcon,
      },
      {
        appSlug: 'airtable_oauth',
        name: 'Airtable',
        get detail() {
          return t('crmExtra.importAirtable');
        },
        icon: IconAirtable as ImportIcon,
      },
    ],
  },
  channels: {
    category: 'channels',
    get headline() {
      return t('connectorImport.createOrImportChannels');
    },
    get pitch() {
      return t('connectorImport.importSlackChannelsPitch');
    },
    get action() {
      return t('connectorImport.importFromSlack');
    },
    get dialogDescription() {
      return t('connectorImport.connectSlackDescription');
    },
    get items() {
      return t('connectorImport.channels');
    },
    get destination() {
      return `${displayName} ${t('connectorImport.channels')}`;
    },
    providers: [
      {
        appSlug: 'slack',
        name: 'Slack',
        get detail() {
          return t('connectorImport.channels');
        },
        icon: IconSlack as ImportIcon,
        ledger: 'slack',
      },
    ],
  },
};

/** Whether a row's rollout flag is on for the user. */
export type FlagOn = (flag: RemoteFlag) => boolean;

/**
 * A category with only the providers offered now: a row waiting on a rollout
 * flag shows while `flagOn` says its flag is on, and a row whose ledger
 * import waits on one is an agent-led import until that flag is on. Pass a
 * reactive `flagOn` (`useImportFlags`) and read the result in a reactive scope.
 */
export function offeredCategory(
  config: ImportCategoryConfig,
  flagOn: FlagOn
): ImportCategoryConfig {
  return {
    ...config,
    providers: config.providers
      .filter((provider) => !provider.flag || flagOn(provider.flag))
      .map((provider) =>
        provider.ledgerFlag && !flagOn(provider.ledgerFlag)
          ? { ...provider, ledger: undefined }
          : provider
      ),
  };
}

/** Where Macro can import an app's data from, if it can. */
export function importSourceFor(
  appSlug: string,
  flagOn: FlagOn
): { config: ImportCategoryConfig; provider: ImportProvider } | undefined {
  for (const category of Object.values(IMPORT_CATEGORIES)) {
    const config = offeredCategory(category, flagOn);
    const provider = config.providers.find((row) => row.appSlug === appSlug);
    if (provider) return { config, provider };
  }
  return undefined;
}

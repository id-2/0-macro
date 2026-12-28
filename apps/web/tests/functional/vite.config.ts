import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type PluginOption } from 'vite';
import { createAppViteConfig } from '../../vite.base';

const directory = fileURLToPath(new URL('.', import.meta.url));
const port = Number(process.env.FUNCTIONAL_TEST_PORT ?? 4191);

/** This bundle ships nowhere, so the production size limits don't apply. */
const SHIPPING_CHECKS = [
  'posthog-source-map-limit',
  'cloudfront-compression-limit',
];
const withoutShippingChecks = (plugins: PluginOption[] = []) =>
  plugins
    .flat()
    .filter(
      (plugin) =>
        !(
          plugin &&
          typeof plugin === 'object' &&
          'name' in plugin &&
          SHIPPING_CHECKS.includes(plugin.name)
        )
    );

export default defineConfig(async (environment) => {
  // The whiteboard tests add sections, arrows and images.
  process.env.VITE_ENABLE_NEW_DOCUMENT_BLOCKS ??= 'true';
  const app = await createAppViteConfig()(environment);
  return {
    ...app,
    base: '/',
    plugins: withoutShippingChecks(app.plugins),
    worker: {
      ...app.worker,
      plugins: () => withoutShippingChecks(app.worker?.plugins?.()),
    },
    cacheDir: 'node_modules/.vite-functional',
    build: {
      ...app.build,
      // node_modules keeps the bundle out of git, tsc and Biome.
      outDir: resolve(directory, '../../node_modules/.functional-dist'),
      minify: false,
      sourcemap: false,
      rolldownOptions: {
        input: {
          documentCollaboration: resolve(
            directory,
            'document-collaboration/index.html'
          ),
          blockViewsPerformance: resolve(
            directory,
            'block-views-performance/index.html'
          ),
          blockViews: resolve(directory, 'block-views/index.html'),
          assignAgents: resolve(directory, 'assign-agents/index.html'),
          blockWhiteboard: resolve(directory, 'block-whiteboard/index.html'),
          agentEvidence: resolve(directory, 'agent-evidence/index.html'),
          buttonGroupFocus: resolve(directory, 'button-group-focus/index.html'),
          viewSkeletons: resolve(directory, 'view-skeletons/index.html'),
          crmPhonePicker: resolve(directory, 'crm-phone-picker/index.html'),
          crmEmailPrivacy: resolve(directory, 'crm-email-privacy/index.html'),
          emailDraftReply: resolve(directory, 'email-draft-reply/index.html'),
          crmContactEmail: resolve(directory, 'crm-contact-email/index.html'),
          extensionTestBundle: resolve(
            directory,
            'extension-test-bundle/index.html'
          ),
          pipelineViewSettings: resolve(
            directory,
            'pipeline-view-settings/index.html'
          ),
          optimisticMutations: resolve(
            directory,
            'optimistic-mutations/index.html'
          ),
          whatsappLinked: resolve(directory, 'whatsapp-linked/index.html'),
          messengerBots: resolve(directory, 'messenger-bots/index.html'),
          appNavigation: resolve(directory, 'app-navigation/index.html'),
          homeDashboard: resolve(directory, 'home-dashboard/index.html'),
          prPageLarge: resolve(directory, 'pr-page-large/index.html'),
          changesPaneLarge: resolve(directory, 'changes-pane-large/index.html'),
          previewAndStageControls: resolve(
            directory,
            'preview-and-stage-controls/index.html'
          ),
          routineTaskPlan: resolve(directory, 'routine-task-plan/index.html'),
          settingsNavigation: resolve(
            directory,
            'settings-navigation/index.html'
          ),
          settingsHubTabs: resolve(
            directory,
            'settings-navigation/hub-tabs.html'
          ),
          ownerAdmin: resolve(directory, 'owner-admin/index.html'),
          workspaceLayouts: resolve(directory, 'workspace-layouts/index.html'),
          integrationsCatalog: resolve(
            directory,
            'integrations-catalog/index.html'
          ),
          settingsSearchTarget: resolve(
            directory,
            'settings-search-target/index.html'
          ),
        },
      },
    },
    server: {
      host: '127.0.0.1',
      port,
      strictPort: true,
      hmr: false,
    },
    preview: {
      host: '127.0.0.1',
      port,
      strictPort: true,
    },
  };
});

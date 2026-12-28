import '../../../src/index.css';
import type { OwnerDomain } from '@app/features/owner-admin/client';
import {
  isOwnerSection,
  OwnerAdminProvider,
  OwnerAdminRoot,
} from '@app/features/owner-admin/OwnerAdmin';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { render } from 'solid-js/web';
import { answer } from './fixtures';

const params = new URLSearchParams(window.location.search);
const section = params.get('section') ?? undefined;

/** The console over invented data: nothing here reaches a server. */
const client = {
  fetchSession: async () => ({
    owner_account_id: 'owner',
    csrf_token: 'fixture',
  }),
  readDomain: async (
    _ctx: unknown,
    _csrf: string,
    domain: OwnerDomain,
    query: Record<string, unknown>
  ) => answer(domain, query),
  fetchAudit: async () => answer('audit', {}),
  previewCommand: async () => {
    throw new Error('The fixture changes nothing');
  },
  executeCommand: async () => {
    throw new Error('The fixture changes nothing');
  },
  downloadExport: async () => ({}),
};

applyTheme((params.has('dark') ? macroDarkTheme : macroLightTheme).id);
render(
  () => (
    <QueryClientProvider client={new QueryClient()}>
      <div class="h-dvh bg-panel text-ink">
        <OwnerAdminProvider
          client={client as never}
          initialSection={isOwnerSection(section) ? section : 'overview'}
        >
          <OwnerAdminRoot />
        </OwnerAdminProvider>
      </div>
    </QueryClientProvider>
  ),
  document.getElementById('root')!
);

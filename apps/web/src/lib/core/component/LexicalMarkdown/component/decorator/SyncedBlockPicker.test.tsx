import { cleanup, render, screen } from '@solidjs/testing-library';
import { afterEach, expect, it, vi } from 'vitest';
import { DocumentSearch } from './SyncedBlockPicker';

vi.mock('@app/features/block-md/queries/markdown-document', () => ({
  loadMarkdownDocument: vi.fn(),
}));
vi.mock('@app/features/property/editors/selectors/entityUtils', () => ({
  useQuickAccessEntities: () => ({ items: () => [], isLoading: () => false }),
}));
vi.mock('@core/collab-surface/CollabMarkdownEditor', () => ({
  CollabMarkdownEditor: () => null,
}));
vi.mock('@service-storage/client', () => ({ storageServiceClient: {} }));

afterEach(cleanup);

it.each([true, false])('takes the focus on opening: %s', async (focus) => {
  render(() => <DocumentSearch focusOnOpen={focus} onPick={() => {}} />);
  await Promise.resolve();
  expect(document.activeElement === screen.getByRole('textbox')).toBe(focus);
});

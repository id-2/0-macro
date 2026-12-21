import { cleanup, render, screen } from '@solidjs/testing-library';
import type { JSX } from 'solid-js';
import { afterEach, expect, it, vi } from 'vitest';
import type { UnknownDocumentData } from '../queries/unknown-document';

vi.mock('@core/component/SharePermissions', () => ({
  getPermissions: vi.fn(),
}));
vi.mock('@core/component/TopBar/shareModal', () => ({
  useShareModal: () => vi.fn(),
}));
vi.mock('@core/util/createFileDownload', () => ({
  createFileDownload: () => ({ start: vi.fn() }),
}));
vi.mock('@queries/storage/documentLoad/documentLoadBundle', () => ({
  invalidateDocumentLoadBundle: vi.fn(),
}));
vi.mock('@queries/storage/file-document', () => ({
  getFileDocumentBlob: vi.fn(),
}));
vi.mock('../queries/unknown-document', () => ({
  loadUnknownDocument: vi.fn(),
}));
vi.mock('../components/file-detail-operations', () => ({
  downloadFileOperation: vi.fn(),
}));
vi.mock('../components/FileDetail', () => ({
  FileDetailLayout: (props: { children: JSX.Element }) => props.children,
  FileDetailLoadGate: () => null,
}));
vi.mock('../../block-spreadsheet/components/SpreadsheetSkeleton', () => ({
  SpreadsheetSkeleton: () => <div>loading</div>,
}));
vi.mock('../../block-spreadsheet/views/UploadedWorkbook', () => ({
  UploadedWorkbookFile: (props: Record<string, unknown>) => (
    <div>
      workbook {String(props.id)} {String(props.version)}{' '}
      {String(props.fileType)}
    </div>
  ),
}));
vi.mock('@block-unknown/component/UnknownFilePreview', () => ({
  UnknownFilePreview: () => <div>no preview</div>,
}));

import { UnknownDetailDocument } from './UnknownDetail';

afterEach(cleanup);

const data = (fileType: string) =>
  ({
    documentMetadata: {
      documentName: 'Budget',
      documentVersionId: 7,
      fileType,
      owner: 'owner',
    },
    userAccessLevel: 'owner',
  }) as unknown as UnknownDocumentData;

it('opens an uploaded Excel workbook in the spreadsheet viewer', async () => {
  render(() => <UnknownDetailDocument documentId="doc" data={data('xlsx')} />);
  expect(await screen.findByText('workbook doc 7 xlsx')).toBeTruthy();
  expect(screen.queryByText('no preview')).toBeNull();
});

it('offers any other file for download', () => {
  render(() => <UnknownDetailDocument documentId="doc" data={data('zip')} />);
  expect(screen.getByText('no preview')).toBeTruthy();
});

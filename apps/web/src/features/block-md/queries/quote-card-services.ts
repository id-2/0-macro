import { invalidateKbAll } from '@app/features/kb/queries/use-kb';
import { createMarkdownFile } from '@core/util/create';
import { storageServiceClient } from '@service-storage/client';
import { registerBlockObject } from '../component/block-object-commands';
import type { QuoteCardServices } from '../component/quote-card';

export const QUOTE_CARD_SERVICES: QuoteCardServices = {
  registerBlock: registerBlockObject,
  createDocument: createMarkdownFile,
  captureRecord: storageServiceClient.kb.createRecord,
  deleteDocument: storageServiceClient.deleteDocument,
  refreshLibrary: invalidateKbAll,
};

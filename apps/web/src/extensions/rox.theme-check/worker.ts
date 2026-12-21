import { exposeWorkerExtension } from '@rox-one/extension-sdk';
import { themeCheckWorker } from './worker-definition';

exposeWorkerExtension(themeCheckWorker);

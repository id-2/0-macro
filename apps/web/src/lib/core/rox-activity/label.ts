import { t } from '@app/lib/i18n';
import type { RoxStage } from './overview';

const keys = {
  idle: 'nav.roxIdle',
  listening: 'nav.roxListening',
  queued: 'nav.roxQueued',
  thinking: 'nav.roxThinking',
  planning: 'nav.roxPlanning',
  searching: 'nav.roxSearching',
  reading: 'nav.roxReading',
  memory: 'nav.roxMemory',
  computing: 'nav.roxComputing',
  writing: 'nav.roxWriting',
  delegating: 'nav.roxDelegating',
  parallel: 'nav.roxParallel',
  tool: 'nav.roxTool',
  syncing: 'nav.roxSyncing',
  verifying: 'nav.roxVerifying',
  approval: 'nav.roxApproval',
  paused: 'nav.roxPaused',
  done: 'nav.roxDone',
  error: 'nav.roxError',
  cancelled: 'nav.roxCancelled',
} as const;

export function roxStageLabel(stage: RoxStage) {
  return t(keys[stage]);
}

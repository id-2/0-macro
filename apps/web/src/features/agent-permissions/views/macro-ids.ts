import { ROX_AGENT_BOT_ID } from '@core/constant/macroAgent';
import { ROX_NEW_BOT_ID } from '@core/constant/macroNew';
import type { RoxIds } from '../core/policy-source';

/** Macro's persona row on the Agents page and the bot policies key it by. */
export const ROX_IDS: RoxIds = {
  persona: ROX_AGENT_BOT_ID,
  agent: ROX_NEW_BOT_ID,
};

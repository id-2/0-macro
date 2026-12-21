/** Why a bot's routine doesn't run although its owner has it on. */
export const BLOCK_REASONS = [
  'bot_paused',
  'failures',
  'daily_limit',
  'bot_cap',
  'missing_connection',
  'needs_login',
  'plan_limit',
  'awaiting_dry_run',
] as const;

export type BlockReason = (typeof BLOCK_REASONS)[number];

/**
 * What blocks a routine as the server sends it, in a fixed order. A routine
 * without a bot has nothing that blocks it; a reason this build doesn't know
 * is left out.
 */
export function readBlockReasons(schedule: object): BlockReason[] {
  const bot = 'bot' in schedule ? schedule.bot : undefined;
  if (!bot || typeof bot !== 'object' || !('block_reasons' in bot)) return [];
  const sent = bot.block_reasons;
  if (!Array.isArray(sent)) return [];
  return BLOCK_REASONS.filter((reason) => sent.includes(reason));
}

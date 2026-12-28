import { createCommand, type LexicalCommand } from 'lexical';

/**
 * Brackets a move of a block to another document. Between the two the block is
 * out of this one, but comes back when the move fails, so nothing should act on
 * its absence until the move settled.
 */
export const BLOCK_MOVE_COMMAND: LexicalCommand<'started' | 'settled'> =
  createCommand('BLOCK_MOVE_COMMAND');

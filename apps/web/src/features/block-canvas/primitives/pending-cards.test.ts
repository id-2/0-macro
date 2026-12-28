import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  hasPendingCards,
  sendCardToBoard,
  takePendingCards,
} from './pending-cards';

const CARD = { id: 'doc-1', name: 'Quote', fileType: 'md' };

describe('pending cards', () => {
  const expired = vi.fn();

  beforeEach(() => {
    vi.useFakeTimers();
    expired.mockClear();
  });
  afterEach(() => {
    takePendingCards('board-1', 'placed');
    takePendingCards('board-2', 'placed');
    vi.useRealTimers();
  });

  it('hands a card once, to its own board', () => {
    sendCardToBoard('board-1', CARD, expired);
    expect(takePendingCards('board-2', 'placed')).toEqual([]);
    expect(hasPendingCards('board-1')).toBe(true);
    expect(takePendingCards('board-1', 'placed')).toEqual([CARD]);
    expect(takePendingCards('board-1', 'placed')).toEqual([]);
  });

  it('sends one card to several boards as the same document', () => {
    for (const board of ['board-1', 'board-2'])
      sendCardToBoard(board, CARD, expired);
    expect(takePendingCards('board-1', 'placed')).toEqual(
      takePendingCards('board-2', 'placed')
    );
  });

  it('says nothing about a card that was placed', () => {
    sendCardToBoard('board-1', CARD, expired);
    takePendingCards('board-1', 'placed');
    vi.advanceTimersByTime(60_001);
    expect(expired).not.toHaveBeenCalled();
  });

  it('drops a card whose board never opened, and says so once', () => {
    sendCardToBoard('board-1', CARD, expired);
    vi.advanceTimersByTime(60_001);
    expect(expired).toHaveBeenCalledOnce();
    expect(hasPendingCards('board-1')).toBe(false);
    expect(takePendingCards('board-1', 'placed')).toEqual([]);
  });
});

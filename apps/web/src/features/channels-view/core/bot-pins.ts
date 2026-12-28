/** How many favorites the legacy mobile Channels grid pins above its conversations. */
export const MAX_PINNED_CHANNELS = 6;

/** Keep the first personal DM in reach even when the phone caps its grid.
 *  The strip's ids are default-first. Never manufacture a missing favorite. */
export function orderBotPins<T extends { id: string }>(
  favorites: readonly T[],
  personal: Iterable<string>
): readonly T[] {
  for (const id of personal) {
    const pin = favorites.find((channel) => channel.id === id);
    if (pin) return [pin, ...favorites.filter((channel) => channel.id !== id)];
  }
  return favorites;
}

/** A bot needs its own shortcut until its real pin is on screen. */
export function unlistedBotPins<T extends { id: string }>(
  bots: readonly T[],
  chatId: (id: string) => string | undefined,
  visible?: ReadonlySet<string>
): readonly T[] {
  if (!visible?.size) return bots;
  return bots.filter(({ id }) => {
    const chat = chatId(id);
    return !chat || !visible.has(chat);
  });
}

/**
 * A single-letter list key pressed without Ctrl, Cmd, or Alt. The physical key
 * counts when the layout types another script, so `S` also works on a Russian
 * layout, where `event.key` is "ы".
 */
export function isPlainLetter(
  event: Pick<KeyboardEvent, 'key' | 'code' | 'metaKey' | 'ctrlKey' | 'altKey'>,
  letter: string
): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey) return false;
  const key = event.key.toLowerCase();
  if (/^[a-z]$/.test(key)) return key === letter;
  return event.code === `Key${letter.toUpperCase()}`;
}

/** The keys that open the actions menu of the item the keyboard is on. */
export function isActionsMenuKey(
  event: Pick<KeyboardEvent, 'key' | 'shiftKey'>
): boolean {
  return event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10');
}

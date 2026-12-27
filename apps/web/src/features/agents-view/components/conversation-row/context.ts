import { createContext, type JSX, useContext } from 'solid-js';
import type { ConversationState } from '../../core/conversation-state';
import type { AgentsMode } from '../../core/mode';

export type ConversationRowProps = {
  id: string;
  title: string;
  kind: AgentsMode;
  state: ConversationState;
  active?: boolean;
  unread?: boolean;
  failed?: boolean;
  waiting?: boolean;
  untitled?: boolean;
  /** What the agent is doing, in words; absent for a chat. */
  statusLabel?: string;
  /** Further facts that tell this row from its neighbours, one per line. */
  facts?: readonly string[];
  ref?: (element: HTMLElement) => void;
  onOpen?: (event: MouseEvent) => void;
  children: JSX.Element;
};

export const ConversationRowContext = createContext<{
  row: ConversationRowProps;
}>();

export function useConversationRow() {
  const context = useContext(ConversationRowContext);
  if (!context) throw new Error('ConversationRowRoot is required');
  return context.row;
}

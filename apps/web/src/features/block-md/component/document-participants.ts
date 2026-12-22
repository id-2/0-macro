import type { DocumentPeer } from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import { isBotPrincipalId } from '@core/constant/macroAgent';
import type { PeerActivity } from '@rox-one/collaboration/collab/awareness';
import { AI_AUTHOR_PREFIX } from '../history/utils';

export type DocumentParticipant = {
  userId: string;
  agent: boolean;
  color: string | undefined;
  activity: PeerActivity;
};

// A user open in several tabs shows once, with its busiest activity.
const RANK: Record<PeerActivity, number> = {
  reading: 0,
  thinking: 1,
  commenting: 2,
  editing: 3,
};

/**
 * One entry per user in the document, people before agents. A peer that sends
 * no activity, or one that does not fit it, shows what it can be doing: an
 * agent is present only while it works, a person by default reads.
 */
export function documentParticipantsOf(
  peers: DocumentPeer[]
): DocumentParticipant[] {
  const byUser = new Map<string, DocumentParticipant>();
  for (const { user, activity } of peers) {
    const { userId } = user;
    if (!userId) continue;
    // AI writers use the same label contract as the remote cursor overlay.
    const agent =
      isBotPrincipalId(userId) ||
      userId.startsWith(AI_AUTHOR_PREFIX) ||
      userId.endsWith('(AI)');
    let shown: PeerActivity;
    if (agent) shown = activity === 'thinking' ? 'thinking' : 'editing';
    else
      shown =
        activity === 'editing' || activity === 'commenting'
          ? activity
          : 'reading';
    const known = byUser.get(userId);
    if (known && RANK[known.activity] >= RANK[shown]) continue;
    byUser.set(userId, { userId, agent, color: user.color, activity: shown });
  }
  return [...byUser.values()].sort((a, b) => Number(a.agent) - Number(b.agent));
}

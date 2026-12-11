// Client-side model for `rox.agent.action-review`.

import type { Host } from '@macro-inc/extension-sdk';

export interface ReviewRecordView {
  readonly callId: string;
  readonly sessionId: string;
  readonly toolName: string;
  readonly modelDecision: 'allow' | 'deny' | null;
  readonly risk: 'low' | 'medium' | 'high' | null;
  readonly reason: string | null;
  readonly hostVerdict: 'run' | 'prompt' | 'refuse';
  readonly effectiveVerdict: 'run' | 'prompt' | 'refuse';
}

export interface ReviewStatusResult {
  readonly sessionId: string;
  readonly reviews: readonly ReviewRecordView[];
}

export async function loadReviews(
  host: Host,
  sessionId: string
): Promise<ReviewRecordView[]> {
  await host.data.sessions.get(sessionId);
  const idx = await host.storage.get<string[]>(`session/${sessionId}/reviews`);
  if (!idx || !Array.isArray(idx.value)) return [];
  const items: ReviewRecordView[] = [];
  for (const callId of idx.value) {
    const rec = await host.storage.get<ReviewRecordView>(
      `review/${sessionId}/${callId}`
    );
    if (rec?.value) items.push(rec.value);
  }
  return items;
}

import { queryClient } from '@queries/client';
import {
  useDraftReplyMutation,
  useDraftReplyWriting,
} from '@queries/email/draft-reply';
import { emailKeys } from '@queries/email/keys';
import type { Accessor } from 'solid-js';
import { match } from 'ts-pattern';

/** What became of a request for a reply draft. */
export type DraftState =
  | 'idle'
  | 'writing'
  | 'created'
  | 'existing'
  | 'skipped'
  | 'failed';

/**
 * Prepares a reply draft for a letter, the same way Mail does. The draft is
 * saved in the letter's thread; sending it is left to the person.
 */
export function usePrepareDraft(threadId: Accessor<string>) {
  const mutation = useDraftReplyMutation(threadId);
  const writing = useDraftReplyWriting(threadId);
  const state = (): DraftState => {
    if (writing()) return 'writing';
    if (mutation.isError) return 'failed';
    if (!mutation.isSuccess) return 'idle';
    return (
      match(mutation.data.outcome)
        .with('created', 'rewritten', () => 'created' as const)
        .with('existing', () => 'existing' as const)
        .with('skipped', () => 'skipped' as const)
        // An outcome this build does not know is not shown as a draft.
        .exhaustive(() => 'failed' as const)
    );
  };
  return {
    state,
    prepare: () => {
      if (writing()) return;
      const thread = threadId();
      mutation.mutate({
        threadId: thread,
        refetchThread: () =>
          queryClient.invalidateQueries({
            queryKey: emailKeys.thread(thread).queryKey,
          }),
        input: {},
      });
    },
  };
}

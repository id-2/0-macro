/** What the public stats site shows of the person's username. */
export type PublicStatsVisibility = 'public' | 'masked';

/** What the stats site says about the signed-in person. */
export type PublicStatsMe = {
  user?: {
    handle?: string;
    role?: 'owner' | 'user';
    visibility?: PublicStatsVisibility;
  } | null;
};

export type PublicStatsAccount =
  | { state: 'unreachable' }
  | { state: 'signedOut' }
  | {
      state: 'signedIn';
      handle: string | null;
      isOwner: boolean;
      /** Undefined when the site didn't say; never guessed. */
      visibility: PublicStatsVisibility | undefined;
    };

/** Reads the stats site's answer about the signed-in person. */
export async function readPublicStatsAccount(
  response: Pick<Response, 'ok' | 'status' | 'json'>
): Promise<PublicStatsAccount> {
  if (response.status === 401) return { state: 'signedOut' };
  if (!response.ok) return { state: 'unreachable' };
  const { user }: PublicStatsMe = await response.json();
  if (!user) return { state: 'signedOut' };
  const known = user.visibility === 'public' || user.visibility === 'masked';
  return {
    state: 'signedIn',
    handle: user.handle || null,
    isOwner: user.role === 'owner',
    visibility: known ? user.visibility : undefined,
  };
}

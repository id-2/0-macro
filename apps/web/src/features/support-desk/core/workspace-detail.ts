import type { SupportChannel } from '@service-storage/support';

type Workspace = Pick<SupportChannel, 'channelId' | 'teamName' | 'teamHandle'>;

const same = (a: string, b: string) =>
  a.trim().toLowerCase() === b.trim().toLowerCase();

/** The handle, unless it only repeats the name. */
export function workspaceHandle(workspace: Workspace): string | undefined {
  return same(workspace.teamHandle, workspace.teamName)
    ? undefined
    : workspace.teamHandle;
}

/** Whether another workspace has the same name, so the name alone misleads. */
export function sharesName(
  workspace: Workspace,
  all: readonly Workspace[]
): boolean {
  return all.some(
    (other) =>
      other.channelId !== workspace.channelId &&
      same(other.teamName, workspace.teamName)
  );
}

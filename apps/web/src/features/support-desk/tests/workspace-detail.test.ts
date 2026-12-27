import { describe, expect, it } from 'vitest';
import { sharesName, workspaceHandle } from '../core/workspace-detail';

const workspace = (
  channelId: string,
  teamName: string,
  teamHandle: string
) => ({
  channelId,
  teamName,
  teamHandle,
});

describe('workspaces with the same name', () => {
  const first = workspace('1', 'Acme', 'Acme');
  const second = workspace('2', 'acme ', 'ACM');
  const other = workspace('3', 'Beta', 'BETA');

  it('are recognized, and a workspace is not its own namesake', () => {
    const all = [first, second, other];
    expect(all.map((each) => sharesName(each, all))).toEqual([
      true,
      true,
      false,
    ]);
  });

  it('show a handle only when it adds something to the name', () => {
    expect(workspaceHandle(first)).toBeUndefined();
    expect(workspaceHandle(second)).toBe('ACM');
    expect(workspaceHandle(other)).toBeUndefined();
  });
});

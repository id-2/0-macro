import type {
  CreateRegisteredSkillPayload,
  CreateSkillBindingPayload,
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillBindingRecord,
  SkillRevisionRecord,
  ToggleRegisteredSkillPayload,
  UpdateRegisteredSkillPayload,
} from '@service-storage/skills';
import { describe, expect, it } from 'vitest';
import {
  type BroadcastChannelLike,
  createSkillsBroadcastBus,
} from './skills-broadcast';
import {
  buildForkDraft,
  isValidSha256Hex,
  parseMarkdownBlocks,
  shortSha256,
} from './skills-catalog';
import {
  createSkillsWorkspaceController,
  type SkillsWorkspaceApiPort,
} from './skills-controller';

class FakeBroadcastHub {
  private readonly peers = new Map<string, Set<FakeBroadcastPeer>>();

  connect(channelName: string): BroadcastChannelLike {
    let group = this.peers.get(channelName);
    if (!group) {
      group = new Set();
      this.peers.set(channelName, group);
    }
    const peer = new FakeBroadcastPeer(group);
    group.add(peer);
    return peer;
  }
}

class FakeBroadcastPeer implements BroadcastChannelLike {
  onmessage: ((event: { data: unknown }) => void) | null = null;
  private closed = false;

  constructor(private readonly group: Set<FakeBroadcastPeer>) {}

  postMessage(message: unknown): void {
    if (this.closed) return;
    for (const peer of this.group) {
      if (peer !== this && !peer.closed && peer.onmessage) {
        peer.onmessage({ data: message });
      }
    }
  }

  close(): void {
    this.closed = true;
    this.group.delete(this);
  }
}

function fakeSha256(content: string): string {
  let acc = 0x811c9dc5;
  for (let i = 0; i < content.length; i += 1) {
    acc ^= content.charCodeAt(i);
    acc = Math.imul(acc, 0x01000193) >>> 0;
  }
  return acc.toString(16).padStart(8, '0').repeat(8);
}

class InMemorySkillsApi implements SkillsWorkspaceApiPort {
  private readonly details = new Map<string, RegisteredSkillDetail>();
  private seq = 1;
  failNextToggle = false;

  constructor() {
    const starterBody =
      '---\nname: research-and-synthesis\ncategory: research\n---\n# Research & Synthesis\n- Verify primary sources\n- Cite exact lines';
    const starterSha = fakeSha256(starterBody);
    const starterRev: SkillRevisionRecord = {
      id: 'rev-starter-1',
      skillId: 'skill-starter-research',
      revisionNumber: 1,
      contentSha256: starterSha,
      markdownBody: starterBody,
      frontmatterJson: { name: 'research-and-synthesis', category: 'research' },
      createdBy: 'system',
      createdAt: '2026-12-20T00:00:00Z',
    };
    this.details.set('skill-starter-research', {
      id: 'skill-starter-research',
      slug: 'research-and-synthesis',
      scopeKind: 'system',
      title: 'Research & Synthesis',
      description: 'Multi-source verification and synthesis briefs.',
      tags: ['research', 'starter'],
      latestRevisionId: starterRev.id,
      latestRevisionNumber: 1,
      latestContentSha256: starterSha,
      latestMarkdownBody: starterBody,
      latestFrontmatterJson: starterRev.frontmatterJson,
      enabled: true,
      activeBindingsCount: 0,
      revisions: [starterRev],
      bindings: [],
      createdAt: '2026-12-20T00:00:00Z',
      updatedAt: '2026-12-20T00:00:00Z',
    });

    const teamBody =
      '# Team Incident Playbook\n1. Acknowledge alert\n2. Post status';
    const teamSha = fakeSha256(teamBody);
    const teamRev: SkillRevisionRecord = {
      id: 'rev-team-1',
      skillId: 'skill-team-ops',
      revisionNumber: 1,
      contentSha256: teamSha,
      markdownBody: teamBody,
      frontmatterJson: {},
      createdBy: 'user-1',
      createdAt: '2026-12-20T01:00:00Z',
    };
    this.details.set('skill-team-ops', {
      id: 'skill-team-ops',
      slug: 'team-incident-playbook',
      scopeKind: 'team',
      ownerTeamId: 'team-ops-1',
      title: 'Team Incident Playbook',
      description: 'Shared incident response workflow.',
      tags: ['ops', 'incidents'],
      latestRevisionId: teamRev.id,
      latestRevisionNumber: 1,
      latestContentSha256: teamSha,
      latestMarkdownBody: teamBody,
      latestFrontmatterJson: {},
      enabled: false,
      activeBindingsCount: 0,
      revisions: [teamRev],
      bindings: [],
      createdAt: '2026-12-20T01:00:00Z',
      updatedAt: '2026-12-20T01:00:00Z',
    });
  }

  async listSkills(): Promise<RegisteredSkillSummary[]> {
    return [...this.details.values()].map(
      ({
        latestMarkdownBody: _m,
        latestFrontmatterJson: _f,
        revisions: _r,
        bindings: _b,
        ...summary
      }) => summary
    );
  }

  async getSkill(skillId: string): Promise<RegisteredSkillDetail> {
    const found = this.details.get(skillId);
    if (!found) throw new Error(`skill not found: ${skillId}`);
    return structuredClone(found);
  }

  async createSkill(
    payload: CreateRegisteredSkillPayload
  ): Promise<RegisteredSkillDetail> {
    const id = `skill-created-${this.seq++}`;
    const source = payload.forkFromSkillId
      ? this.details.get(payload.forkFromSkillId)
      : undefined;
    const body =
      payload.markdownBody ?? source?.latestMarkdownBody ?? '# Skill';
    const sha = fakeSha256(body);
    const rev: SkillRevisionRecord = {
      id: `rev-${this.seq++}`,
      skillId: id,
      revisionNumber: 1,
      contentSha256: sha,
      markdownBody: body,
      frontmatterJson: payload.frontmatterJson ?? {},
      createdBy: 'user-1',
      createdAt: '2026-12-20T02:00:00Z',
    };
    const detail: RegisteredSkillDetail = {
      id,
      slug: payload.slug ?? 'custom-skill',
      scopeKind: payload.scopeKind ?? 'personal',
      ownerUserId:
        (payload.scopeKind ?? 'personal') === 'personal' ? 'user-1' : null,
      ownerTeamId: payload.ownerTeamId ?? null,
      forkedFromSkillId: payload.forkFromSkillId ?? null,
      title: payload.title ?? 'Custom Skill',
      description: payload.description ?? '',
      tags: payload.tags ?? [],
      latestRevisionId: rev.id,
      latestRevisionNumber: 1,
      latestContentSha256: sha,
      latestMarkdownBody: body,
      latestFrontmatterJson: rev.frontmatterJson,
      enabled: true,
      activeBindingsCount: 0,
      revisions: [rev],
      bindings: [],
      createdAt: '2026-12-20T02:00:00Z',
      updatedAt: '2026-12-20T02:00:00Z',
    };
    this.details.set(id, detail);
    return structuredClone(detail);
  }

  async updateSkill(
    skillId: string,
    payload: UpdateRegisteredSkillPayload
  ): Promise<RegisteredSkillDetail> {
    const existing = this.details.get(skillId);
    if (!existing) throw new Error('not found');
    const revisions = [...existing.revisions];
    let latestRev = revisions[0];
    if (payload.markdownBody) {
      const nextNum = latestRev.revisionNumber + 1;
      latestRev = {
        id: `rev-${this.seq++}`,
        skillId,
        revisionNumber: nextNum,
        contentSha256: fakeSha256(payload.markdownBody),
        markdownBody: payload.markdownBody,
        frontmatterJson:
          payload.frontmatterJson ?? existing.latestFrontmatterJson,
        createdBy: 'user-1',
        createdAt: '2026-12-20T03:00:00Z',
      };
      revisions.unshift(latestRev);
    }
    const updated: RegisteredSkillDetail = {
      ...existing,
      title: payload.title ?? existing.title,
      slug: payload.slug ?? existing.slug,
      description: payload.description ?? existing.description,
      tags: payload.tags ?? existing.tags,
      latestRevisionId: latestRev.id,
      latestRevisionNumber: latestRev.revisionNumber,
      latestContentSha256: latestRev.contentSha256,
      latestMarkdownBody: latestRev.markdownBody,
      revisions,
      updatedAt: '2026-12-20T03:00:00Z',
    };
    this.details.set(skillId, updated);
    return structuredClone(updated);
  }

  async archiveSkill(
    skillId: string
  ): Promise<{ skillId: string; archivedAt: string }> {
    const existing = this.details.get(skillId);
    if (!existing) throw new Error('not found');
    const archivedAt = '2026-12-20T04:00:00Z';
    this.details.set(skillId, { ...existing, archivedAt });
    return { skillId, archivedAt };
  }

  async toggleSkill(skillId: string, payload: ToggleRegisteredSkillPayload) {
    if (this.failNextToggle) {
      this.failNextToggle = false;
      throw new Error('simulated toggle failure');
    }
    const existing = this.details.get(skillId);
    if (!existing) throw new Error('not found');
    const updatedAt = '2026-12-20T05:00:00Z';
    this.details.set(skillId, {
      ...existing,
      enabled: payload.enabled,
      updatedAt,
    });
    return {
      skillId,
      enabled: payload.enabled,
      pinnedRevisionId: payload.pinnedRevisionId ?? null,
      updatedAt,
    };
  }

  async createBinding(
    payload: CreateSkillBindingPayload
  ): Promise<SkillBindingRecord> {
    const existing = this.details.get(payload.skillId);
    if (!existing) throw new Error('skill not found');
    const targetRev =
      existing.revisions.find((r) => r.id === payload.pinnedRevisionId) ??
      existing.revisions[0];
    const binding: SkillBindingRecord = {
      id: `binding-${this.seq++}`,
      targetKind: payload.targetKind,
      targetId: payload.targetId,
      skillId: existing.id,
      skillSlug: existing.slug,
      skillTitle: existing.title,
      pinnedRevisionId: targetRev.id,
      pinnedRevisionNumber: targetRev.revisionNumber,
      pinnedSha256: targetRev.contentSha256,
      createdBy: 'user-1',
      createdAt: '2026-12-20T06:00:00Z',
    };
    const nextBindings = [
      binding,
      ...existing.bindings.filter(
        (b) =>
          !(
            b.targetKind === payload.targetKind &&
            b.targetId === payload.targetId
          )
      ),
    ];
    this.details.set(existing.id, {
      ...existing,
      bindings: nextBindings,
      activeBindingsCount: nextBindings.length,
    });
    return structuredClone(binding);
  }

  async deleteBinding(bindingId: string) {
    for (const [skillId, detail] of this.details.entries()) {
      if (detail.bindings.some((b) => b.id === bindingId)) {
        const nextBindings = detail.bindings.filter((b) => b.id !== bindingId);
        this.details.set(skillId, {
          ...detail,
          bindings: nextBindings,
          activeBindingsCount: nextBindings.length,
        });
        return { bindingId, deleted: true };
      }
    }
    throw new Error('binding not found');
  }
}

describe('skills workspace catalog filtering, runtime BroadcastChannel sync, forking, and bindings', () => {
  it('filters catalog tabs and search queries while maintaining live tab counts', async () => {
    const hub = new FakeBroadcastHub();
    const api = new InMemorySkillsApi();
    const tabA = createSkillsWorkspaceController({
      api,
      bus: createSkillsBroadcastBus({
        tabId: 'tab-a',
        channelFactory: (name) => hub.connect(name),
      }),
    });

    await tabA.refresh();
    expect(tabA.snapshot().counts).toEqual({
      all: 2,
      enabled: 1,
      starter: 1,
      personal: 0,
      team: 1,
    });

    expect(tabA.setTab('enabled').filteredItems.map((s) => s.slug)).toEqual([
      'research-and-synthesis',
    ]);
    expect(tabA.setTab('team').filteredItems.map((s) => s.slug)).toEqual([
      'team-incident-playbook',
    ]);

    tabA.setTab('all');
    expect(tabA.setQuery('incidents').filteredItems.map((s) => s.slug)).toEqual(
      ['team-incident-playbook']
    );

    tabA.dispose();
  });

  it('synchronizes runtime toggles across tabs via BroadcastChannel and rolls back failed toggles', async () => {
    const hub = new FakeBroadcastHub();
    const api = new InMemorySkillsApi();
    const tabA = createSkillsWorkspaceController({
      api,
      bus: createSkillsBroadcastBus({
        tabId: 'tab-a',
        channelFactory: (name) => hub.connect(name),
      }),
    });
    const tabB = createSkillsWorkspaceController({
      api,
      bus: createSkillsBroadcastBus({
        tabId: 'tab-b',
        channelFactory: (name) => hub.connect(name),
      }),
    });

    await tabA.refresh();
    await tabB.refresh();

    // Disable starter skill in Tab A -> Tab B immediately reflects enabled=false via BroadcastChannel.
    await tabA.toggleSkill('skill-starter-research', false);
    expect(
      tabA.snapshot().items.find((s) => s.id === 'skill-starter-research')
        ?.enabled
    ).toBe(false);
    expect(tabA.snapshot().invalidationCount).toBe(0);

    expect(
      tabB.snapshot().items.find((s) => s.id === 'skill-starter-research')
        ?.enabled
    ).toBe(false);
    expect(tabB.snapshot().selectedDetail?.enabled).toBe(false);
    expect(tabB.snapshot().invalidationCount).toBe(1);

    // Failed API toggle rolls back optimistic state without broadcasting to peer tabs.
    api.failNextToggle = true;
    await expect(
      tabA.toggleSkill('skill-starter-research', true)
    ).rejects.toThrow('simulated toggle failure');
    expect(
      tabA.snapshot().items.find((s) => s.id === 'skill-starter-research')
        ?.enabled
    ).toBe(false);
    expect(tabB.snapshot().invalidationCount).toBe(1);

    tabA.dispose();
    tabB.dispose();
  });

  it('forks a starter skill, appends immutable SHA-256 revisions, and manages digest-pinned bindings', async () => {
    const hub = new FakeBroadcastHub();
    const api = new InMemorySkillsApi();
    const tabA = createSkillsWorkspaceController({
      api,
      bus: createSkillsBroadcastBus({
        tabId: 'tab-a',
        channelFactory: (name) => hub.connect(name),
      }),
    });

    await tabA.refresh();
    const starterDetail = await tabA.selectSkill('skill-starter-research');

    // Parse markdown instructions and frontmatter metadata cleanly.
    const parsed = parseMarkdownBlocks(starterDetail.latestMarkdownBody);
    expect(parsed.frontmatterEntries).toEqual([
      ['name', 'research-and-synthesis'],
      ['category', 'research'],
    ]);
    expect(parsed.blocks[0]).toEqual({
      kind: 'heading',
      level: 1,
      text: 'Research & Synthesis',
    });

    // Fork starter skill into personal scope (strips 'starter' tag).
    const forkDraft = buildForkDraft(starterDetail);
    expect(forkDraft.tagsInput).toBe('research');
    const forked = await tabA.createOrForkSkill(forkDraft);
    expect(forked.scopeKind).toBe('personal');
    expect(forked.forkedFromSkillId).toBe('skill-starter-research');
    expect(forked.latestRevisionNumber).toBe(1);
    expect(isValidSha256Hex(forked.latestContentSha256)).toBe(true);

    // Publish revision 2 with updated markdown body: revision 1 stays immutable.
    const rev1Sha = forked.latestContentSha256;
    const rev1Id = forked.latestRevisionId;
    const v2 = await tabA.publishRevision(forked.id, {
      ...forkDraft,
      markdownBody:
        '# Custom Research v2\n1. Check primary datasets\n2. Record citations',
    });
    expect(v2.latestRevisionNumber).toBe(2);
    expect(v2.latestContentSha256).not.toBe(rev1Sha);
    expect(v2.revisions).toHaveLength(2);
    expect(v2.revisions[1]?.id).toBe(rev1Id);
    expect(v2.revisions[1]?.contentSha256).toBe(rev1Sha);
    expect(shortSha256(v2.latestContentSha256)).toHaveLength(12);

    // Pin revision 1 to a routine and revision 2 (latest) to an agent.
    const routineBinding = await tabA.addBinding({
      targetKind: 'routine',
      targetId: 'routine-weekly-brief',
      skillId: forked.id,
      pinnedRevisionId: rev1Id,
    });
    expect(routineBinding.pinnedRevisionNumber).toBe(1);
    expect(routineBinding.pinnedSha256).toBe(rev1Sha);

    const agentBinding = await tabA.addBinding({
      targetKind: 'agent',
      targetId: 'agent-analyst',
      skillId: forked.id,
    });
    expect(agentBinding.pinnedRevisionNumber).toBe(2);
    expect(agentBinding.pinnedSha256).toBe(v2.latestContentSha256);
    expect(tabA.snapshot().selectedDetail?.activeBindingsCount).toBe(2);

    await tabA.removeBinding(forked.id, routineBinding.id);
    expect(tabA.snapshot().selectedDetail?.activeBindingsCount).toBe(1);

    tabA.dispose();
  });
});

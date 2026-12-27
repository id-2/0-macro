import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import type {
  CreateRegisteredSkillPayload,
  CreateSkillBindingPayload,
  RegisteredSkillDetail,
  RegisteredSkillSummary,
  SkillBindingRecord,
  SkillBindingTargetKind,
  SkillRevisionRecord,
  ToggleRegisteredSkillPayload,
  UpdateRegisteredSkillPayload,
} from '@service-storage/skills';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createSignal, onCleanup, onMount } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest';
import { SkillCatalogPane } from '../components/SkillCatalogPane';
import {
  SkillEditorDialog,
  type SkillEditorDialogMode,
} from '../components/SkillEditorDialog';
import { SkillInspectorPane } from '../components/SkillInspectorPane';
import {
  type BroadcastChannelLike,
  createSkillsBroadcastBus,
} from '../core/skills-broadcast';
import {
  buildEditRevisionDraft,
  buildForkDraft,
  createEmptySkillDraft,
  type SkillDraftFormValues,
  type SkillsFilterTab,
  shortSha256,
} from '../core/skills-catalog';
import {
  createSkillsWorkspaceController,
  type SkillsControllerSnapshot,
  type SkillsWorkspaceApiPort,
} from '../core/skills-controller';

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

function deterministicSha256(content: string): string {
  let acc = 0x811c9dc5;
  for (let i = 0; i < content.length; i += 1) {
    acc ^= content.charCodeAt(i);
    acc = Math.imul(acc, 0x01000193) >>> 0;
  }
  return acc.toString(16).padStart(8, '0').repeat(8);
}

class FakeSkillsApi implements SkillsWorkspaceApiPort {
  private readonly details = new Map<string, RegisteredSkillDetail>();
  private seq = 1;

  constructor() {
    const starterMarkdown =
      '---\nname: research-and-synthesis\n---\n# Research & Synthesis\n- Verify primary sources';
    const starterSha = deterministicSha256(starterMarkdown);
    const starterRev: SkillRevisionRecord = {
      id: 'rev-starter-1',
      skillId: 'skill-starter-1',
      revisionNumber: 1,
      contentSha256: starterSha,
      markdownBody: starterMarkdown,
      frontmatterJson: { name: 'research-and-synthesis' },
      createdBy: 'system',
      createdAt: '2026-12-20T00:00:00Z',
    };
    this.details.set('skill-starter-1', {
      id: 'skill-starter-1',
      slug: 'research-and-synthesis',
      scopeKind: 'system',
      title: 'Research & Synthesis',
      description: 'Structured primary-source research workflow.',
      tags: ['research', 'starter'],
      latestRevisionId: starterRev.id,
      latestRevisionNumber: 1,
      latestContentSha256: starterSha,
      latestMarkdownBody: starterMarkdown,
      latestFrontmatterJson: starterRev.frontmatterJson,
      enabled: true,
      activeBindingsCount: 0,
      revisions: [starterRev],
      bindings: [],
      createdAt: '2026-12-20T00:00:00Z',
      updatedAt: '2026-12-20T00:00:00Z',
    });

    const teamMarkdown =
      '# Team Standup Digest\nSummarize blockers and owners.';
    const teamSha = deterministicSha256(teamMarkdown);
    const teamRev: SkillRevisionRecord = {
      id: 'rev-team-1',
      skillId: 'skill-team-1',
      revisionNumber: 1,
      contentSha256: teamSha,
      markdownBody: teamMarkdown,
      frontmatterJson: {},
      createdBy: 'user-1',
      createdAt: '2026-12-20T01:00:00Z',
    };
    this.details.set('skill-team-1', {
      id: 'skill-team-1',
      slug: 'team-standup-digest',
      scopeKind: 'team',
      ownerTeamId: 'team-eng',
      title: 'Team Standup Digest',
      description: 'Daily engineering standup synthesis.',
      tags: ['standup', 'team'],
      latestRevisionId: teamRev.id,
      latestRevisionNumber: 1,
      latestContentSha256: teamSha,
      latestMarkdownBody: teamMarkdown,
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
    if (!found) throw new Error(`missing skill ${skillId}`);
    return structuredClone(found);
  }

  async createSkill(
    payload: CreateRegisteredSkillPayload
  ): Promise<RegisteredSkillDetail> {
    const id = `skill-personal-${this.seq++}`;
    const body = payload.markdownBody ?? '# Custom Skill';
    const sha = deterministicSha256(body);
    const rev: SkillRevisionRecord = {
      id: `rev-personal-${this.seq++}`,
      skillId: id,
      revisionNumber: 1,
      contentSha256: sha,
      markdownBody: body,
      frontmatterJson: {},
      createdBy: 'user-1',
      createdAt: '2026-12-20T02:00:00Z',
    };
    const detail: RegisteredSkillDetail = {
      id,
      slug: payload.slug || 'forked-research',
      scopeKind: payload.scopeKind ?? 'personal',
      ownerUserId: 'user-1',
      ownerTeamId: payload.ownerTeamId ?? null,
      forkedFromSkillId: payload.forkFromSkillId ?? null,
      title: payload.title ?? 'Forked Skill',
      description: payload.description ?? '',
      tags: payload.tags ?? [],
      latestRevisionId: rev.id,
      latestRevisionNumber: 1,
      latestContentSha256: sha,
      latestMarkdownBody: body,
      latestFrontmatterJson: {},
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
    const current = this.details.get(skillId);
    if (!current) throw new Error('missing skill');
    const revisions = [...current.revisions];
    let latest = revisions[0];
    if (payload.markdownBody) {
      latest = {
        id: `rev-personal-${this.seq++}`,
        skillId,
        revisionNumber: latest.revisionNumber + 1,
        contentSha256: deterministicSha256(payload.markdownBody),
        markdownBody: payload.markdownBody,
        frontmatterJson: current.latestFrontmatterJson,
        createdBy: 'user-1',
        createdAt: '2026-12-20T03:00:00Z',
      };
      revisions.unshift(latest);
    }
    const updated: RegisteredSkillDetail = {
      ...current,
      title: payload.title ?? current.title,
      slug: payload.slug ?? current.slug,
      description: payload.description ?? current.description,
      tags: payload.tags ?? current.tags,
      latestRevisionId: latest.id,
      latestRevisionNumber: latest.revisionNumber,
      latestContentSha256: latest.contentSha256,
      latestMarkdownBody: latest.markdownBody,
      revisions,
      updatedAt: '2026-12-20T03:00:00Z',
    };
    this.details.set(skillId, updated);
    return structuredClone(updated);
  }

  async archiveSkill(skillId: string) {
    return { skillId, archivedAt: '2026-12-20T04:00:00Z' };
  }

  async toggleSkill(skillId: string, payload: ToggleRegisteredSkillPayload) {
    const current = this.details.get(skillId);
    if (!current) throw new Error('missing skill');
    const updatedAt = '2026-12-20T05:00:00Z';
    this.details.set(skillId, {
      ...current,
      enabled: payload.enabled,
      updatedAt,
    });
    return {
      skillId,
      enabled: payload.enabled,
      pinnedRevisionId: null,
      updatedAt,
    };
  }

  async createBinding(
    payload: CreateSkillBindingPayload
  ): Promise<SkillBindingRecord> {
    const current = this.details.get(payload.skillId);
    if (!current) throw new Error('missing skill');
    const rev =
      current.revisions.find((r) => r.id === payload.pinnedRevisionId) ??
      current.revisions[0];
    const binding: SkillBindingRecord = {
      id: `binding-${this.seq++}`,
      targetKind: payload.targetKind,
      targetId: payload.targetId,
      skillId: current.id,
      skillSlug: current.slug,
      skillTitle: current.title,
      pinnedRevisionId: rev.id,
      pinnedRevisionNumber: rev.revisionNumber,
      pinnedSha256: rev.contentSha256,
      createdBy: 'user-1',
      createdAt: '2026-12-20T06:00:00Z',
    };
    const nextBindings = [binding, ...current.bindings];
    this.details.set(current.id, {
      ...current,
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
    throw new Error('missing binding');
  }
}

function ControlledSkillsWorkspaceHarness(props: {
  api: SkillsWorkspaceApiPort;
  hub: FakeBroadcastHub;
  tabId: string;
}) {
  const controller = createSkillsWorkspaceController({
    api: props.api,
    bus: createSkillsBroadcastBus({
      tabId: props.tabId,
      channelFactory: (name) => props.hub.connect(name),
    }),
  });

  const [snap, setSnap] = createSignal<SkillsControllerSnapshot>(
    controller.snapshot()
  );
  const [dialogMode, setDialogMode] = createSignal<SkillEditorDialogMode>({
    kind: 'closed',
  });

  const sync = () => setSnap(controller.snapshot());

  onMount(() => {
    const unsub = controller.subscribe(sync);
    void controller.refresh().then(sync);
    onCleanup(() => {
      unsub();
      controller.dispose();
    });
  });

  return (
    <div data-testid={`workspace-${props.tabId}`}>
      <SkillCatalogPane
        items={snap().filteredItems}
        counts={snap().counts}
        tab={snap().tab}
        query={snap().query}
        selectedSkillId={snap().selectedSkillId}
        loading={false}
        error={false}
        togglingId={undefined}
        onTabChange={(next: SkillsFilterTab) => {
          controller.setTab(next);
          sync();
        }}
        onQueryChange={(q) => {
          controller.setQuery(q);
          sync();
        }}
        onSelectSkill={(id) => {
          void controller.selectSkill(id).then(sync);
        }}
        onToggleSkill={(id, enabled) => {
          void controller.toggleSkill(id, enabled).then(sync);
        }}
        onOpenNewSkill={() =>
          setDialogMode({ kind: 'create', initial: createEmptySkillDraft() })
        }
        onRetry={() => {
          void controller.refresh().then(sync);
        }}
      />

      <SkillInspectorPane
        detail={snap().selectedDetail}
        loading={false}
        toggling={false}
        bindingBusy={false}
        onBackMobile={() => {}}
        onToggle={(id, enabled) => {
          void controller.toggleSkill(id, enabled).then(sync);
        }}
        onFork={(detail) =>
          setDialogMode({ kind: 'fork', initial: buildForkDraft(detail) })
        }
        onEditRevision={(detail) =>
          setDialogMode({
            kind: 'edit',
            skillId: detail.id,
            initial: buildEditRevisionDraft(detail),
          })
        }
        onArchive={(id) => {
          void controller.archiveSkill(id).then(sync);
        }}
        onAddBinding={async (params: {
          skillId: string;
          targetKind: SkillBindingTargetKind;
          targetId: string;
          pinnedRevisionId?: string;
        }) => {
          await controller.addBinding(params);
          sync();
          return true;
        }}
        onRemoveBinding={(skillId, bindingId) => {
          void controller.removeBinding(skillId, bindingId).then(sync);
        }}
      />

      <SkillEditorDialog
        mode={dialogMode()}
        submitting={false}
        onClose={() => setDialogMode({ kind: 'closed' })}
        onSubmit={async (values: SkillDraftFormValues) => {
          const mode = dialogMode();
          if (mode.kind === 'edit') {
            await controller.publishRevision(mode.skillId, values);
          } else {
            await controller.createOrForkSkill(values);
          }
          setDialogMode({ kind: 'closed' });
          sync();
        }}
      />
    </div>
  );
}

const origResizeObserver = globalThis.ResizeObserver;
const origScrollTo = window.scrollTo;

beforeAll(() => {
  setInterfaceLanguage('en');
});

afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

beforeEach(() => {
  window.scrollTo = (() => {}) as typeof window.scrollTo;
  globalThis.ResizeObserver = class {
    observe() {}
    disconnect() {}
    unobserve() {}
  } as unknown as typeof ResizeObserver;
});

afterEach(() => {
  cleanup();
  window.scrollTo = origScrollTo;
  globalThis.ResizeObserver = origResizeObserver;
});

describe('/app/skills workspace UI components', () => {
  it('renders starter and team skills, filters by search, forks a starter skill, and binds targets', async () => {
    const api = new FakeSkillsApi();
    const hub = new FakeBroadcastHub();

    render(() => (
      <ControlledSkillsWorkspaceHarness api={api} hub={hub} tabId="primary" />
    ));

    await waitFor(() => {
      expect(
        screen.getByTestId('skill-card-research-and-synthesis')
      ).toBeTruthy();
      expect(screen.getByTestId('skill-card-team-standup-digest')).toBeTruthy();
    });

    // Search input filters down to the matching skill card.
    const searchInput = screen.getByTestId('skills-search-input');
    fireEvent.input(searchInput, { target: { value: 'standup' } });
    expect(
      screen.queryByTestId('skill-card-research-and-synthesis')
    ).toBeNull();
    expect(screen.getByTestId('skill-card-team-standup-digest')).toBeTruthy();

    // Clear search and fork the selected starter skill.
    fireEvent.input(searchInput, { target: { value: '' } });
    const forkBtn = await screen.findByTestId('skill-fork-starter-button');
    fireEvent.click(forkBtn);

    const createForkSubmit = await screen.findByRole('button', {
      name: 'Create Fork',
    });
    fireEvent.click(createForkSubmit);

    // Forked personal skill becomes selected in the inspector with revision v1 and SHA-256 badge.
    await waitFor(() => {
      expect(screen.getByTestId('skill-publish-revision-button')).toBeTruthy();
    });
    const forkedDetail = await api.getSkill('skill-personal-1');
    expect(
      screen.getAllByText(
        `sha256:${shortSha256(forkedDetail.latestContentSha256, 12)}`
      ).length
    ).toBeGreaterThan(0);

    // Add an agent binding and verify it renders in Target Bindings, then remove it.
    const targetInput = screen.getByLabelText('Target ID or slug');
    fireEvent.input(targetInput, { target: { value: 'agent-research-bot' } });
    fireEvent.click(screen.getByRole('button', { name: 'Pin Binding' }));

    await waitFor(() => {
      expect(screen.getByText('agent-research-bot')).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Unbind' }));
    await waitFor(() => {
      expect(screen.queryByText('agent-research-bot')).toBeNull();
    });
  });

  it('propagates runtime Enable/Disable switch clicks across peer tabs via BroadcastChannel', async () => {
    const api = new FakeSkillsApi();
    const hub = new FakeBroadcastHub();

    render(() => (
      <div>
        <ControlledSkillsWorkspaceHarness api={api} hub={hub} tabId="tab-1" />
        <ControlledSkillsWorkspaceHarness api={api} hub={hub} tabId="tab-2" />
      </div>
    ));

    const switches = await screen.findAllByRole('switch', {
      name: 'Toggle Research & Synthesis',
    });
    expect(switches).toHaveLength(2);
    expect((switches[0] as HTMLInputElement).checked).toBe(true);
    expect((switches[1] as HTMLInputElement).checked).toBe(true);

    fireEvent.click(switches[0]!);

    await waitFor(() => {
      const updated = screen.getAllByRole('switch', {
        name: 'Toggle Research & Synthesis',
      });
      expect((updated[0] as HTMLInputElement).checked).toBe(false);
      expect((updated[1] as HTMLInputElement).checked).toBe(false);
    });
  });
});

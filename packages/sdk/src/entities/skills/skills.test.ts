import { describe, expect, test } from 'bun:test';
import { Rox } from '../../macro';
import { RoxNotFoundError } from '../../utils';
import { Agent } from '../agents/agent';
import { SkillBinding } from './binding';
import { SkillSession } from './session';
import { RegisteredSkill } from './skill';

describe('Skills SDK namespace and handles', () => {
  test('wraps list, create, fork, update, toggle, archive, bindings, and durable session load/unload', async () => {
    const calls: Array<{ op: string; args?: unknown }> = [];
    const rox = new Rox({ token: 'test-key', webAppUrl: 'https://rox.one' });
    const now = '2026-12-20T12:00:00Z';
    const sha1 = 'a'.repeat(64);
    const sha2 = 'b'.repeat(64);

    const summaryDto = {
      id: 'skill-1',
      slug: 'research-and-synthesis',
      scopeKind: 'system' as const,
      ownerUserId: null,
      ownerTeamId: null,
      extensionPackageId: null,
      forkedFromSkillId: null,
      title: 'Research & Synthesis',
      description: 'Structured synthesis instructions.',
      tags: ['research', 'starter'],
      latestRevisionId: 'rev-1',
      latestRevisionNumber: 1,
      latestContentSha256: sha1,
      enabled: true,
      pinnedRevisionId: null,
      activeBindingsCount: 1,
      createdAt: now,
      updatedAt: now,
      archivedAt: null,
    };

    const bindingDto = {
      id: 'bind-1',
      targetKind: 'agent' as const,
      targetId: 'agent-alpha',
      skillId: 'skill-fork-1',
      skillSlug: 'custom-research',
      skillTitle: 'Custom Research',
      pinnedRevisionId: 'rev-2',
      pinnedRevisionNumber: 2,
      pinnedSha256: sha2,
      createdBy: 'user-1',
      createdAt: now,
    };

    const detailDto = {
      ...summaryDto,
      id: 'skill-fork-1',
      slug: 'custom-research',
      scopeKind: 'personal' as const,
      ownerUserId: 'user-1',
      forkedFromSkillId: 'skill-1',
      title: 'Custom Research',
      latestRevisionId: 'rev-2',
      latestRevisionNumber: 2,
      latestContentSha256: sha2,
      latestMarkdownBody: '# Custom Research\nVerify sources.',
      latestFrontmatterJson: {},
      revisions: [
        {
          id: 'rev-2',
          skillId: 'skill-fork-1',
          revisionNumber: 2,
          contentSha256: sha2,
          markdownBody: '# Custom Research\nVerify sources.',
          frontmatterJson: {},
          createdBy: 'user-1',
          createdAt: now,
        },
      ],
      bindings: [bindingDto],
    };

    const sessionStateDto = {
      sessionId: 'sess-1',
      loadedSkills: [
        {
          skillId: 'skill-fork-1',
          slug: 'custom-research',
          title: 'Custom Research',
          description: 'Structured synthesis instructions.',
          scopeKind: 'personal' as const,
          revisionId: 'rev-2',
          revisionNumber: 2,
          contentSha256: sha2,
          markdownBody: '# Custom Research\nVerify sources.',
          runtimeEnabled: true,
          loadedAt: now,
        },
      ],
      effectiveSkills: [
        {
          skillId: 'skill-fork-1',
          slug: 'custom-research',
          title: 'Custom Research',
          description: 'Structured synthesis instructions.',
          scopeKind: 'personal' as const,
          revisionId: 'rev-2',
          revisionNumber: 2,
          contentSha256: sha2,
          markdownBody: '# Custom Research\nVerify sources.',
          runtimeEnabled: true,
          loadedAt: now,
        },
      ],
      journal: [
        {
          id: 'j-1',
          sessionId: 'sess-1',
          skillId: 'skill-fork-1',
          revisionId: 'rev-2',
          action: 'loaded' as const,
          createdAt: now,
        },
      ],
    };

    Object.assign(rox._client.storage, {
      skillsV1List: async (args: unknown) => {
        calls.push({ op: 'skillsV1List', args });
        return {
          data: { items: [summaryDto] },
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1Create: async (args: unknown) => {
        calls.push({ op: 'skillsV1Create', args });
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1Get: async (args: unknown) => {
        calls.push({ op: 'skillsV1Get', args });
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1Update: async (args: unknown) => {
        calls.push({ op: 'skillsV1Update', args });
        return {
          data: detailDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1Toggle: async (args: unknown) => {
        calls.push({ op: 'skillsV1Toggle', args });
        return {
          data: {
            skillId: 'skill-fork-1',
            enabled: false,
            pinnedRevisionId: null,
            updatedAt: now,
          },
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1Archive: async (args: unknown) => {
        calls.push({ op: 'skillsV1Archive', args });
        return {
          data: { skillId: 'skill-fork-1', archivedAt: now },
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1ListBindings: async (args: unknown) => {
        calls.push({ op: 'skillsV1ListBindings', args });
        return {
          data: { items: [bindingDto] },
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1CreateBinding: async (args: unknown) => {
        calls.push({ op: 'skillsV1CreateBinding', args });
        return {
          data: bindingDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1DeleteBinding: async (args: unknown) => {
        calls.push({ op: 'skillsV1DeleteBinding', args });
        return {
          data: { bindingId: 'bind-1', deleted: true },
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1GetSession: async (args: unknown) => {
        calls.push({ op: 'skillsV1GetSession', args });
        return {
          data: sessionStateDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1LoadSessionSkill: async (args: unknown) => {
        calls.push({ op: 'skillsV1LoadSessionSkill', args });
        return {
          data: sessionStateDto,
          response: new Response(null, { status: 200 }),
        };
      },
      skillsV1UnloadSessionSkill: async (args: unknown) => {
        calls.push({ op: 'skillsV1UnloadSessionSkill', args });
        return {
          data: {
            ...sessionStateDto,
            loadedSkills: [],
            effectiveSkills: [],
          },
          response: new Response(null, { status: 200 }),
        };
      },
    });

    const catalog = await rox.skills.list({ enabledOnly: true });
    expect(catalog).toHaveLength(1);
    const starter = catalog[0];
    if (!starter) throw new Error('expected starter skill');
    expect(starter).toBeInstanceOf(RegisteredSkill);
    expect(starter.webUrl()).toBe('https://rox.one/skills?skill=skill-1');
    expect(starter.toJSON()).toMatchObject({
      id: 'skill-1',
      url: 'https://rox.one/skills?skill=skill-1',
    });

    const forked = await rox.skills.create({
      forkFrom: starter,
      title: 'Custom Research',
      tags: ['research'],
    });
    expect(forked).toBeInstanceOf(RegisteredSkill);
    expect(await forked.latestContentSha256()).toBe(sha2);

    await forked.update({
      markdownBody: '# Custom Research\nVerify sources.',
    });
    const toggleRes = await forked.toggle({ enabled: false });
    expect(toggleRes.enabled).toBe(false);

    const agentHandle = rox.agents.byId('agent-alpha');
    const binding = await forked.bind({
      target: { kind: 'agent', agent: agentHandle },
      expectedSha256: sha2,
    });
    expect(binding).toBeInstanceOf(SkillBinding);
    const hydratedTarget = await binding.target();
    expect(hydratedTarget.kind).toBe('agent');
    if (hydratedTarget.kind === 'agent') {
      expect(hydratedTarget.agent).toBeInstanceOf(Agent);
      expect(hydratedTarget.agent.id).toBe('agent-alpha');
    }

    const routineHandle = rox.routines.byId('routine-weekly');
    const listedBindings = await rox.skills.listBindings({
      target: { kind: 'routine', routine: routineHandle },
    });
    expect(listedBindings).toHaveLength(1);

    const createdViaNs = await rox.skills.createBinding({
      skill: forked,
      target: { kind: 'agent', agent: agentHandle },
    });
    expect(createdViaNs.id).toBe('bind-1');

    const session = rox.skills.session('sess-1');
    expect(session).toBeInstanceOf(SkillSession);
    const state = await session.state();
    expect(state.effectiveSkills).toHaveLength(1);
    await session.load({ skill: forked });
    const afterUnload = await session.unload({ slug: 'custom-research' });
    expect(afterUnload.effectiveSkills).toHaveLength(0);

    await binding.delete();
    await forked.archive();

    await expect(
      rox.skills.binding('missing-binding').pinnedSha256(),
    ).rejects.toBeInstanceOf(RoxNotFoundError);

    expect(calls.map((c) => c.op)).toEqual([
      'skillsV1List',
      'skillsV1Create',
      'skillsV1Update',
      'skillsV1Toggle',
      'skillsV1CreateBinding',
      'skillsV1ListBindings',
      'skillsV1CreateBinding',
      'skillsV1GetSession',
      'skillsV1LoadSessionSkill',
      'skillsV1UnloadSessionSkill',
      'skillsV1DeleteBinding',
      'skillsV1Archive',
      'skillsV1ListBindings',
    ]);
  });
});

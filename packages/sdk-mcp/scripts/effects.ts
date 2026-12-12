import { createHash } from 'node:crypto';
import { z } from 'zod';
import type { capabilityIndex } from './capabilities';

type Index = ReturnType<typeof capabilityIndex>;
type Operation = Index['operations'][number];

// Number nodes by traversal order. Shared helpers and cycles stay explicit,
// while unrelated edits that shift file offsets do not invalidate a review.
function fingerprint(operation: Operation, definitions: Index['definitions']) {
  const ids = new Map([[operation.definition, 0]]);
  const graph = [];
  for (const id of ids.keys()) {
    const node = definitions[id];
    if (!node) throw new Error(`Missing definition ${id}`);
    const calls = node.calls.map((next) => {
      if (!ids.has(next)) ids.set(next, ids.size);
      return ids.get(next);
    });
    graph.push([
      node.file,
      node.sha256,
      calls,
      node.requests.map((r) => r.key),
      node.boundaries.map((b) => b.expression),
    ]);
  }
  const { readOnlyHint, destructiveHint, idempotentHint, openWorldHint } =
    operation.annotations;
  const input = [
    operation.hint,
    readOnlyHint,
    destructiveHint,
    idempotentHint,
    openWorldHint,
    graph,
  ];
  return createHash('sha256').update(JSON.stringify(input)).digest('hex');
}

type Effect = {
  kind:
    | 'access.cancelRequest'
    | 'access.readDirect'
    | 'access.readRequests'
    | 'access.request'
    | 'access.revokeDirect'
    | 'access.setDirect'
    | 'comment.publish'
    | 'document.copy'
    | 'document.download'
    | 'document.purge'
    | 'document.read'
    | 'document.replaceContent'
    | 'document.restore'
    | 'document.save'
    | 'document.shareWithChannel'
    | 'document.trash'
    | 'email.send'
    | 'message.publish'
    | 'team.invite';
  when?:
    | 'opts.permanent = true'
    | 'opts.permanent absent or false'
    | 'accessLevel present'
    | 'accessLevel absent'
    | 'text is null';
  documentAccess?: 'owner' | 'view';
};

type Review = { fingerprint: string; effects: Effect[] };

// These labels describe possible SDK actions. Document access levels are
// observations from the corresponding handlers, never credentials or grants.
const REVIEWS = new Map<string, Review>();
REVIEWS.set('Document.delete', {
  fingerprint:
    '6991915d628bccbb6a9338456df1589b00ce7bdea02ab7ce4ebe6f19971c77ff',
  effects: [
    {
      kind: 'document.trash',
      when: 'opts.permanent absent or false',
      documentAccess: 'owner',
    },
    {
      kind: 'document.purge',
      when: 'opts.permanent = true',
      documentAccess: 'owner',
    },
  ],
});
REVIEWS.set('Document.restore', {
  fingerprint:
    'ccf0edddec9f64b7564860750ff9e051fd1b77cb3d81b43d6fdfb960881a75a0',
  effects: [{ kind: 'document.restore', documentAccess: 'owner' }],
});
REVIEWS.set('Document.content', {
  fingerprint:
    '497e6dd39aeb282fe9188fb149b63da619719f27eab68d20b0f521d3fed45652',
  effects: [
    { kind: 'document.read', documentAccess: 'view' },
    { kind: 'document.download', when: 'text is null' },
  ],
});
REVIEWS.set('Document.save', {
  fingerprint:
    '5d64fa1ca33dbd36e18823e0db3e2b66e3dcf8d633072016b4be9563466052ac',
  effects: [{ kind: 'document.save' }],
});
REVIEWS.set('Document.setContent', {
  fingerprint:
    '835fe07235d7b4edc8642c031db780aff368004b2f77fd33dbcbcb7458ef5e2f',
  effects: [{ kind: 'document.replaceContent' }],
});
REVIEWS.set('Document.copy', {
  fingerprint:
    '1ff17c2bfdc2573a0a0669556039a5b1813b1112c7e536e647a2ed87d56f2aee',
  effects: [{ kind: 'document.copy' }],
});
REVIEWS.set('Document.shareWithChannel', {
  fingerprint:
    '1de0b3b75304b0cc1db0ccc45f6df8546e84c4e50218ac612ad3e90a55776d5f',
  effects: [{ kind: 'document.shareWithChannel' }],
});
REVIEWS.set('Document.comment', {
  fingerprint:
    '898013f6903e9dc8e23adf7ee69537983e8163ffe20967ffdfd78dcfe16727c9',
  effects: [{ kind: 'comment.publish' }],
});
REVIEWS.set('Channel.send', {
  fingerprint:
    'e0f07e60f2d371d6c6c88d2cf3e15c0235d923a5abd054b66e9540550ae1da67',
  effects: [{ kind: 'message.publish' }],
});
REVIEWS.set('Team.invite', {
  fingerprint:
    'e799c969e9ba6edda1f33e368fbc8041732d15856311508dd162e1d9a903f7ab',
  effects: [{ kind: 'team.invite' }],
});
REVIEWS.set('email.send', {
  fingerprint:
    'c743ee0f3d8f513832819ee3ac4559adffa0b457d1fa1874b55389e9d96296c8',
  effects: [{ kind: 'email.send' }],
});
REVIEWS.set('email.sendConfirmed', {
  fingerprint:
    'cd9ba3bb73db6aba76185627ea999b4b4946952e7e290cb8de1a83deac9d3794',
  effects: [{ kind: 'email.send' }],
});

// Only these receivers were checked against the shared EntityAccess methods.
for (const entity of [
  'AgentSession',
  'CallRecord',
  'Chat',
  'Database',
  'Document',
  'EmailThread',
  'Harness',
  'Initiative',
  'Project',
]) {
  REVIEWS.set(entity + '.access.state', {
    fingerprint:
      '3bd1bbe232ad8af740f2d1efafcaac06832ddcf5d03e2ce8698bd50fb16b8c4e',
    effects: [{ kind: 'access.readRequests' }],
  });
  REVIEWS.set(entity + '.access.direct', {
    fingerprint:
      'aa385a4f2bc705bb14bdba7893afb086b2acd0d7e8ae8a698a6d5e7dfca3100f',
    effects: [{ kind: 'access.readDirect' }],
  });
  REVIEWS.set(entity + '.access.request', {
    fingerprint:
      '1fdbe9904f067a0f0ddb8eddffd096ce2cf6e8131e9f06714bd8d56683c04bc0',
    effects: [{ kind: 'access.readRequests' }, { kind: 'access.request' }],
  });
  REVIEWS.set(entity + '.access.submit', {
    fingerprint:
      '573a4bf4c86eb1f3d3b08ce42956bf6f0ee64819a4c3c573382946e9175aae85',
    effects: [{ kind: 'access.request' }],
  });
  REVIEWS.set(entity + '.access.cancel', {
    fingerprint:
      'bc16cf3bee6f366cf1650078c86e5ed1479198f3ad16620ae120ab4f20a0b716',
    effects: [{ kind: 'access.cancelRequest' }],
  });
  REVIEWS.set(entity + '.access.grant', {
    fingerprint:
      '79293a03fa16ed6ca683e3042539eb84229aa9aac773f1c8e705c4815f3f15b3',
    effects: [
      { kind: 'access.setDirect', when: 'accessLevel present' },
      { kind: 'access.revokeDirect', when: 'accessLevel absent' },
    ],
  });
  REVIEWS.set(entity + '.access.remove', {
    fingerprint:
      'd7619dfdde5e48852d2ebac92d5dd152d9a47c45c457cef8ef4151eaa8e568af',
    effects: [{ kind: 'access.revokeDirect' }],
  });
}

export function describeOperation(
  index: Pick<Index, 'definitions' | 'missingRoutes'>,
  operation: Operation
) {
  const { name, group, hint, routeKeys, annotations, groupDifferences } =
    operation;
  const hash = fingerprint(operation, index.definitions);
  const review = REVIEWS.get(name);
  const missingRoutes = routeKeys.filter((key) =>
    index.missingRoutes.includes(key)
  );
  const evidence = {
    name,
    group,
    hint,
    annotations,
    groupDifferences,
    routeKeys,
    missingRoutes,
    fingerprint: hash,
  };
  if (!review)
    return { ...evidence, status: 'unmapped', effects: null } as const;
  if (missingRoutes.length || hash !== review.fingerprint)
    return { ...evidence, status: 'stale', effects: null } as const;
  return { ...evidence, status: 'mapped', effects: review.effects } as const;
}

const deleteOptions = z.strictObject({
  opts: z.strictObject({ permanent: z.boolean().optional() }).optional(),
});
const grantOptions = z.strictObject({
  accessLevel: z.enum(['view', 'comment', 'edit']).optional(),
});

// Accept only the discriminating options. Never request an id, token or body.
export function preview(
  operation: {
    name: string;
    effects: { kind: string; when?: string }[] | null;
  },
  options: unknown
) {
  if (!operation.effects)
    throw new Error(`No current rule for ${operation.name}`);
  let condition: Effect['when'];
  if (operation.name === 'Document.delete') {
    condition = deleteOptions.parse(options).opts?.permanent
      ? 'opts.permanent = true'
      : 'opts.permanent absent or false';
  } else if (operation.name.endsWith('.access.grant')) {
    condition = grantOptions.parse(options).accessLevel
      ? 'accessLevel present'
      : 'accessLevel absent';
  } else {
    throw new Error(`No option preview for ${operation.name}`);
  }
  const effect = operation.effects.find((entry) => entry.when === condition);
  if (!effect) throw new Error(`Missing rule for ${condition}`);
  return effect;
}

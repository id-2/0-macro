import { createHash } from 'node:crypto';
import { conditionFor, type Effect } from '../src/policy';
import type { capabilityIndex } from './capabilities';

type Index = ReturnType<typeof capabilityIndex>;
type Operation = Index['operations'][number];
export type EffectDefinition = {
  file: string;
  sha256: string;
  calls: readonly string[];
  requests: readonly { key: string }[];
  boundaries: readonly { expression: string }[];
};
export type EffectGraph = {
  definitions: Readonly<Record<string, EffectDefinition>>;
  missingRoutes: readonly string[];
};

// Number nodes by traversal order. Shared helpers and cycles stay explicit,
// while unrelated edits that shift file offsets do not invalidate a review.
function fingerprint(
  operation: Operation,
  definitions: EffectGraph['definitions']
) {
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

// These receivers use the same permission lookup in entity.ts and the
// storage get_entity_permission handler. A new receiver still needs review.
for (const entity of [
  'AgentSession',
  'CallRecord',
  'Channel',
  'Chat',
  'Company',
  'Contact',
  'Document',
  'EmailThread',
  'ExternalChat',
  'ForeignEntity',
  'Message',
  'Project',
  'User',
]) {
  REVIEWS.set(entity + '.permission', {
    fingerprint:
      '1b83cda28f7132f267b3132c03a25927047d6c7355b469a00cf98ea2433afabf',
    effects: [{ kind: 'access.readPermission' }],
  });
}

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

// Only the named SDK graphs were reviewed against their handlers. Sharing
// reads can still require edit (chat) or ownership (calls and databases).
// The document lookup validates the actual response before minting a handle.
// HTTP method alone cannot establish read-only behavior.
const reviewedReads: [
  name: string,
  kind: Effect['kind'],
  fingerprint: string,
][] = [
  [
    'AgentSession.sharePermissions',
    'access.readSharing',
    'e5c9ab3b0e6e835295fccbcebe5241f110bab9621807389972ba9b3f35274b50',
  ],
  [
    'CallRecord.sharePermissions',
    'access.readSharing',
    '9deb1885d0ad0822382e01c08c9d9653a359e67dbab09fa74c82c1c8c862311a',
  ],
  [
    'Chat.sharePermissions',
    'access.readSharing',
    '016744f0a2d67ea4a8347ba0854f4daca0a481ec1c1f13698afe417218a3b02f',
  ],
  [
    'Database.sharePermissions',
    'access.readSharing',
    '80dd7a00bffd9470d8a9c433db9be4496c0bb2830f10d1cbdc234caff5f52428',
  ],
  [
    'ExternalChat.permissions',
    'access.readSharing',
    '644b4345736b24ea5f24a705cf3416df9f31f62f4a6984eb94ef79b326b905ec',
  ],
  [
    'Document.teamShare',
    'access.readTeamShare',
    'e74bc00f9096b7e8ee37eef00d1408231bffa59e508b3a16f3d908d056540fb0',
  ],
  [
    'Database.columnCasts',
    'database.readColumnCasts',
    '168d550f2e09bf4e4c26b1f7f3fd9ddd0e759f3e4059f6e62750e9712e46ac6d',
  ],
  [
    'DatabaseColumn.casts',
    'database.readColumnCasts',
    'faabfadcd231495676e3a0347d1cf44fde09e0482366428031d3fb058a8c6935',
  ],
  [
    'Database.viewPositions',
    'database.readViewPositions',
    '020328c3edab14d8bd73eb14723adfbd2fd5badaf46de2e2ac153dac12a5bfdc',
  ],
  [
    'DatabaseView.positions',
    'database.readViewPositions',
    'df3536adc0c935e527979008f675d05dd96615fab85326e1844dcbde7e6d5b90',
  ],
  [
    'documents.byTeamSlug',
    'document.lookupByTeamSlug',
    '72d329ebaae25642acab87e8d7c5ec3094cfe4cd0fa950f890eaf80ba1a63d23',
  ],
  [
    'Document.shortId',
    'document.read',
    'b64e80ccac70b5ff0fc7db52d84c34a295d5c4ff374c33c5f8af69799a6d063f',
  ],
  [
    'Document.contentWithRevision',
    'document.read',
    'f2736184b82e34c6add050a69443c3001127c08f91d66bd72d0e9835aef1f335',
  ],
  [
    'Document.readPresentation',
    'document.read',
    '21846c4a2a4b3c4fbe2459beb2ef9fad4412a5bbec7612a6f5e58c63e6cdfeff',
  ],
  [
    'Document.readWord',
    'document.read',
    'b7629661a10cba39abf63a70304506dc2465ae0f5b80b4bda0d04b0c656abdb6',
  ],
  [
    'Document.readDesign',
    'document.read',
    'f69e3533ea3a221c3f936e26b0d0d9c16853d18e6059189a17a46be9379e6c12',
  ],
  [
    'Document.readPhotoshop',
    'document.read',
    '474fa01f61317bb2dd71f0d72dee80c3d94e155e841ee7001fe66c99b30b77b8',
  ],
  [
    'Document.readIllustrator',
    'document.read',
    '6e7022717798ac5a52694b38e94d1cfd9a824d969be840aeafb6184dbcfb009d',
  ],
  [
    'Document.canvas.scene',
    'document.read',
    '30bd06fc29d9784a48054c1e3ebc02e2e28ba253da66af77a0b9d5482c03cc6f',
  ],
  [
    'Document.anchors',
    'document.readAnchors',
    '0e4f232c938db4ba101937de5f40fcd4b498f069ce7f0f15a4af5d39cd4c8d9b',
  ],
  [
    'Document.skillDescription',
    'document.readSkillDescription',
    '01feca3c17403f32f1cf84cd600c1bcee70b0147fea8962c35f3d5bb93ce32ed',
  ],
  [
    'ExternalChat.delivery',
    'externalChat.readDelivery',
    'f5a11092f9bd47af8e353c90fc305c4d9cbbb8256b978e6cd6895021e15a9743',
  ],
  [
    'Initiative.description',
    'initiative.readDescription',
    'a3c08cfc068a9ccad1db7ce4ed1e239c367defeca2b377d36806d01cc769c8bb',
  ],
  [
    'AgentSession.autoArchive',
    'session.readAutoArchive',
    '42cbd2b3dfef6c01efa110e8d5602aa4cf2d1e4b929e88db7b4ac11d82b2a181',
  ],
  [
    'AgentSession.pullRequests',
    'session.readPullRequests',
    'c8937357b3af98cd50d38dc4584bd6efd1c8cfcca0d1f8bd2fb685c4ad3ec5f6',
  ],
  [
    'Spreadsheet.calculate',
    'spreadsheet.calculate',
    '4d7c1d0f1f18c0595892ef9f8d3744a1bdd0c135c3301c95523edb05d8744228',
  ],
  [
    'Spreadsheet.read',
    'spreadsheet.read',
    'f64432875fc2d16ec32df5dd197d51c20da0687cf8be5d43b6095f04af49ba63',
  ],
  [
    'Document.branchName',
    'task.readBranchName',
    '85469ee69eb605592b278f78ca1e716a79b8a57fd79049fac2a48b2da45b5307',
  ],
  [
    'Document.githubPullRequests',
    'task.readPullRequests',
    '2f83625bc37ae186b65e56989badf930548063e20d75de449c4c485b38271431',
  ],
  [
    'Contact.readPhones',
    'contact.readPhones',
    '3d138bc0b76b3088a43c3c7ebccf9572301dbc78d4b4cf14e7a2e746719d4e6b',
  ],
  [
    'Company.contacts',
    'company.readContacts',
    'f8a6c6b3000a095586f2f8f3495f7f8b73c5180eb3d555870708a88ee13bbc73',
  ],
  [
    'Database.rowHistory',
    'database.readRowHistory',
    '766a5b1622eb96eb2d05c69a08ccbe4b94214f47ca7b1078f81d60dd06367816',
  ],
  [
    'DatabaseRow.history',
    'database.readRowHistory',
    '8551fee659286584b32901d4794fcd4250abbd68c2c8d29f8b00e17632cf12d9',
  ],
  [
    'EmailThread.calendarInvitations',
    'email.readInvitations',
    '1c42293a622595048698cad11c1b66b22d1af3455b170ded65db684dbe06bcc1',
  ],
  [
    'EmailThread.readReceipts',
    'email.readReceipts',
    '9740281ca243eaec509a1db2ea23fa842401db0b133ef49e45dfd570ef5265b7',
  ],
  [
    'ExternalChat.messageAttachments',
    'externalChat.readAttachments',
    '7749015eace3a9001f1c71f833c68fc62e0b2b61a2fc2324e9aa815b27874a4f',
  ],
  [
    'Routine.history',
    'routine.readHistory',
    '5ab2137b58ca65509f299fe35c3bc857c26916de616e596bfa5142706e34c790',
  ],
  [
    'AgentSession.queue',
    'session.readQueue',
    'b3c5642606c27bcfbcdcd2d4c521366c71dabe7ce894c62a3bf7d1e281917c9a',
  ], // Single-route reads whose handlers only call service getters or lists.
  // Meeting lists carry invitation tokens and mail filters carry addresses.
  [
    'Channel.myAccessRequest',
    'access.readRequests',
    '936f8e183d8e65926810e3b6ef092f4ab5b09d67ad0ac33834558b71f64f6ad9',
  ],
  [
    'CrmPipeline.sharePermissions',
    'access.readSharing',
    '0048deb7ec11709f095c321e30d2b74426cb71a4e0af2ad15bd81b0fed6e30b6',
  ],
  [
    'Form.sharePermissions',
    'access.readSharing',
    '141edc60f2153852eb79b2b1cfde938da0c97c01ec495321c9e6ed05425d66f4',
  ],
  [
    'Bot.channels',
    'agent.list',
    '18a01366a718b10cbd2ad5f7c8b2103ccc55a53b58dd456af2ccf1058dda907c',
  ],
  [
    'Channel.bots',
    'agent.list',
    '0e61e303429e9b67ec0d5216f87b4c8a65ae680ba2d51046f769c166bd149b1a',
  ],
  [
    'bots.list',
    'agent.list',
    '89fbe6118dd43ac0a664d6ac22747967bb71c8550c30094895f9b9c8f63f52b4',
  ],
  [
    'bots.me',
    'agent.list',
    '3ebe4b6b56a4515f0616f9ce0b0142d452aa3ce50034e031fce84e59b1862e84',
  ],
  [
    'agents.coding',
    'agent.readSettings',
    '7ecbb9b0dae22443a28f8577c9d4743e380f0244833cf3c028f5e88e851123fc',
  ],
  [
    'agents.conversationDefaults',
    'agent.readSettings',
    'ef1d04e927b82cc801ed924c35ecac7ceac26d6025838402f68d16f3295325fb',
  ],
  [
    'calendar.booking.links',
    'calendar.readBookingSettings',
    'bb05bf4971eb800bf7301a7c52db912f24faab8cbe5ad033734649dde7d01cf0',
  ],
  [
    'calendar.booking.settings',
    'calendar.readBookingSettings',
    '6815087d8fa9930cfa6240a2052b1f084b8e084771779207218dba108f69a1b7',
  ],
  [
    'calls.active',
    'call.readActive',
    '7b115017738f048319400254ca644a6430ecee1d99c2dc3cc5781437c692e494',
  ],
  [
    'meetings.active',
    'call.readMeetingLinks',
    'e959d8aea128d68c10cb9495d1abfc2090e912b41e3c651bc1d00d620ff4ac35',
  ],
  [
    'meetings.list',
    'call.readMeetingLinks',
    'b2a19ccecb2b033fc7460bf3c9cd9b52dca42f3cc74f7a5cc133497c2122ed2e',
  ],
  [
    'channels.labels.list',
    'channel.readLabels',
    '70f03803eefdeed572c789c74cdcac0181aad9f386acdfc89b958b1758a86d6a',
  ],
  [
    'crm.emailPrivacy.get',
    'crm.readEmailPrivacy',
    '61478c2389ad5b12fc9233b8a4640f12c2bf8db59611fc612da1b36c4fdbc1cf',
  ],
  [
    'crm.emailPrivacy.settings',
    'crm.readEmailPrivacy',
    'fc4e575f5348afe4ee30f743f678a22f10f0d166214c18dd21c0616095f0a038',
  ],
  [
    'crm.access',
    'crm.readSettings',
    'a5ee7c5edf0b08504425645db497413406310b0847f5a1b173637167e9968e2c',
  ],
  [
    'crm.blockedDomains',
    'crm.readSettings',
    '2d122b6c5897bdb14b201838eaf5856aff8e1f1fb1818d1df96a43e48c0f9e77',
  ],
  [
    'crm.pipelines.list',
    'crm.readSettings',
    '77ad46010305f48e5d90100b3ef1fdd3880809791b2587383b5c87ac1b28a5d4',
  ],
  [
    'crm.pipelines.listWithFields',
    'crm.readSettings',
    '5edaece1f9ed185026684b6fda905fe83163671bc3df244b2f3b8cf0edfa26eb',
  ],
  [
    'crm.settings',
    'crm.readSettings',
    '6cb94a1cf2ac3fadfe16e4dea939c20137e96a9ca87697a17e4cce8752df3629',
  ],
  [
    'crm.stages',
    'crm.readSettings',
    '9c7d6080b7d2ec14f8146c9cd0aa018cd89a963d9c8f2a51fea795708c2aa593',
  ],
  [
    'databases.list',
    'database.list',
    '62a6e6acffe966dbef93a6a6cb8ed330fe2533cdc52e3a134186cf09feb08491',
  ],
  [
    'email.filters',
    'email.readFilters',
    'af7de422c03c49b8d44b30d636f9976235805e67e2677a5f58ec82792bef7db5',
  ],
  [
    'EmailMessage.operationStatus',
    'email.readOperationStatus',
    '5f7ab6e1c637478ca57f4eda1fd54b5fb93e0a7b527d79a0cc96965288deb078',
  ],
  [
    'Link.settingsOperations',
    'email.readSettings',
    '2b9e5560edf5893a8d11789005dd2daa899fa9e646448318e8125b55c4c42fdb',
  ],
  [
    'email.connectionProviders',
    'email.readSettings',
    '2f9571607b45ee1ffa951eef4dd50e6b5d8deed551799642b71dff94448b1224',
  ],
  [
    'email.labels',
    'email.readSettings',
    'ac8773d46116bdbc355247ebf539cf33901f5be0517ea2fe76300046b2dabefc',
  ],
  [
    'Harness.residents',
    'harness.list',
    'a9d5775b1ff3f63ae658f25a2c12910cd2cf05cdad1870d9045fd9bb43e01e65',
  ],
  [
    'harnesses.directory',
    'harness.list',
    '237efd7011649e715e690e954977029ca47e695f89f57e0338c5628f5fa8cc10',
  ],
  [
    'harnesses.list',
    'harness.list',
    '3227b563d0302563739e72224f444011099c692e1037d8397163268131c3a8df',
  ],
  [
    'initiatives.summaries',
    'initiative.list',
    'a449a1aedb08474c875bd7884fac3e1941a6ee2b89e927bd02a3c0f310e9a5ca',
  ],
  [
    'AgentSession.notificationSettings',
    'notification.readSettings',
    '2f746e799dce6cad554e3da49a9697e2d8bc63bb8862f7294b6dead354e45e13',
  ],
  [
    'Channel.notificationSettings',
    'notification.readSettings',
    'e3238e3009c50a08cf0538986d19135917a1b88d61ea1fc3637c9d22aac0d50e',
  ],
  [
    'notifications.preferences',
    'notification.readSettings',
    'bc46385344c34a12aa04e14e6dd9d72afb709d41e64b61d103080dfddb282e7e',
  ],
  [
    'Routine.runCosts',
    'routine.readLimits',
    'dede652cb1ef8773cf81472388859b4f67af916b3bcfc8cb75d1e3093cb0e928',
  ],
  [
    'agents.dailyLimit',
    'routine.readLimits',
    '27c6f748759224c5c4e8c404588d60128eaa76fe061fa3240fab6731462fb6e7',
  ],
  [
    'Routine.template',
    'routine.readTemplate',
    'b5f3467645ab1b84be0d86b0f5791957e663c5e965139d53951683c443260202',
  ],
  [
    'agentSessions.autoArchivePreferences',
    'session.readPreferences',
    '05ca252221b99657348e8c682578e431b58966d24cd8ec9b607ef9c813f37058',
  ],
  [
    'agentSessions.codingPreferences',
    'session.readPreferences',
    '0f2cd2ca488f07f15a0489f81ed8ddb46456f03a91e62338a3e46734ef5d22b9',
  ],
  [
    'agentSessions.defaultSandboxSize',
    'session.readPreferences',
    '644e66f43873ce3db40dc9736d3402309e1e8581b169360b10490d8237f00125',
  ],
  [
    'Team.members',
    'team.read',
    '41fa4efb36c6ee877860761dab35dec1cc910016333b7a9bfddcfae89a1feeaa',
  ],
  [
    'teams.current',
    'team.read',
    'f51a2b7e88421662f7cfb43a2c66f4b554c63db63d632fc8f3727875d47471c5',
  ],
  [
    'teams.list',
    'team.read',
    '5f896efc04473470544dd4cc3b9e64e143bb4c5f87663a0c79a6c10c59a3c4f1',
  ],
  [
    'time.timer',
    'time.readTimer',
    '08dfac321cf94999be3eb090c329197829a27eb1173df943cdcf84e080eb9a54',
  ],
  [
    'users.me',
    'user.readSelf',
    '20e34eed4fe8c798860fb0bae006798d422bbeee781163ca84cf2e6fe8c70f49',
  ],
];

for (const [name, kind, fingerprint] of reviewedReads) {
  const documentView =
    name.startsWith('Document.') ||
    name.startsWith('Spreadsheet.') ||
    name === 'documents.byTeamSlug';
  const effect: Effect = documentView
    ? { kind, documentAccess: 'view' }
    : { kind };
  REVIEWS.set(name, { fingerprint, effects: [effect] });
}

export function describeOperation(index: EffectGraph, operation: Operation) {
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
  const condition = conditionFor(operation.name, options);
  const effect = operation.effects.find((entry) => entry.when === condition);
  if (!effect) throw new Error(`Missing rule for ${condition}`);
  return effect;
}

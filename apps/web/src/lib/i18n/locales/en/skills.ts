export default {
  title: 'Skills',
  subtitle:
    'Instructions your agents and routines follow when a task calls for them.',
  loading: 'Loading skills…',
  loadError: 'Unable to load skills right now.',
  saveError: 'Unable to save skill changes.',
  toggleError: 'Unable to turn the skill on or off. It stays as it was.',
  bindingError: 'Unable to update target binding.',
  retry: 'Retry',
  backToCatalog: 'Back to catalog',

  tabsLabel: 'Filter skills',
  tabAll: 'All',
  tabEnabled: 'Enabled',
  tabStarter: 'Starter',
  tabPersonal: 'Personal',
  tabTeam: 'Team',

  searchPlaceholder: 'Search skills…',
  actionNewSkill: 'New skill',
  actionForkStarter: 'Fork Starter Skill',
  actionForkSkill: 'Fork Skill',
  actionNewRevision: 'Edit',
  actionArchive: 'Archive',
  actionCancel: 'Cancel',
  actionCreate: 'Create Skill',
  actionCreateFork: 'Create Fork',
  actionPublish: 'Publish Revision',

  scopeSystem: 'Starter',
  scopePersonal: 'Personal',
  scopeTeam: 'Team',
  scopeExtension: 'Extension',

  statusEnabled: 'Enabled',
  statusDisabled: 'Disabled',
  toggleAriaLabel: 'Toggle {{title}}',

  revisionBadge: 'Version {{version}}',
  bindingsCount: {
    one: '{{count}} binding',
    other: '{{count}} bindings',
  },

  emptyTitle: 'No matching skills',
  emptyDescription: 'Change the filter or search, or create a new skill.',

  inspectorEmptyTitle: 'Select a skill to inspect',
  inspectorEmptyDescription:
    'Its instructions, versions and where it is used appear here.',
  sectionInstructions: 'Instructions',
  sectionRevisions: 'Versions',
  sectionBindings: 'Where it is used',

  forkedFromBadge: 'Copy',
  copyDigestLabel: 'Copy SHA-256 digest',
  revisionMeta: 'Author: {{author}}',

  bindingsEmpty:
    'Not pinned to any agent or routine. Rox can still pick it when a task calls for it.',
  bindingTargetKindLabel: 'Target type',
  bindingTargetIdLabel: 'Target ID or slug',
  bindingTargetIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  bindingRevisionLabel: 'Version',
  bindingRevisionLatest: 'Latest: version {{version}}',
  bindingAddButton: 'Pin Binding',
  bindingRemoveButton: 'Unbind',
  targetAgent: 'Agent',
  targetRoutine: 'Routine',
  targetTeammate: 'Teammate',

  dialogCreateTitle: 'New Skill',
  dialogForkTitle: 'Fork Starter Skill',
  dialogEditTitle: 'Publish New Skill Revision',
  fieldScopeLabel: 'Who can use it',
  fieldTeamIdLabel: 'Team ID',
  fieldTeamIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  fieldTitleLabel: 'Title',
  fieldTitlePlaceholder: 'Customer Escalation Triage',
  fieldSlugLabel: 'Slug',
  fieldSlugPlaceholder: 'customer-escalation-triage',
  fieldDescriptionLabel: 'Short description',
  fieldDescriptionPlaceholder: 'When and how agents should apply this skill.',
  fieldTagsLabel: 'Tags',
  fieldTagsPlaceholder: 'support, triage, escalations',
  fieldMarkdownLabel: 'Instructions',
  fieldMarkdownPlaceholder:
    '# Goal\nDescribe step-by-step instructions for the agent...',

  shownCount: '{{shown}} of {{total}}',
  numberHint: 'A number is the place in the list as filtered now, not a rank.',
  explainSystem: 'Built into Rox and read-only. Make a copy to change it.',
  explainPersonal: 'Yours alone: only you see and change it.',
  explainTeam: 'Shared with the team that owns it.',
  explainExtension:
    'Comes with an extension and is read-only. Make a copy to change it.',
  explainRevision:
    'A version is the number of a saved text. Publishing a change adds the next version and leaves the earlier ones as they were.',
  effectOn:
    'On for you. Rox picks this skill when a task calls for it, and the agents and routines below always get it. Turning it off affects only you: it stops reaching them at once, and the pins stay.',
  effectOff:
    'Off for you. Your agents and routines don’t get this skill, even those it is pinned to. The pins are kept and work again once you turn it on.',
  hiddenByTab:
    'This skill isn’t in “{{tab}}”. It stays open so you can finish with it.',
  hiddenBySearch:
    'This skill doesn’t match the search. It stays open so you can finish with it.',
  showInList: 'Show in the list',
  emptyTabTitle: 'Nothing in “{{tab}}”',
  emptySearchTitle: 'Nothing found',
  clearFilters: 'Show all skills',
  detailError: 'Unable to load this skill.',
  readingTranslation: 'Translation',
  readingOriginal: 'Original',
  readingLabel: 'Text to show',
  translationNote:
    'A translation for reading. Agents follow the original in English, which stays unchanged.',
  summaryNote:
    'A short retelling for reading. Agents follow the full original in English, which stays unchanged.',
  outdatedNote:
    'This version has no translation yet, so the original is shown.',
  copyInstructions: 'Copy the original instructions',
  viewingRevision:
    'Showing version {{version}}. The current one is version {{latest}}.',
  backToLatest: 'Show the current version',
  viewRevision: 'Show version {{version}}',
  viewRevisionShort: 'Show',
  currentRevision: 'Current',
  authorSystem: 'Rox',
  authorYou: 'you',
  technicalDetails: 'Technical details',
  techSlug: 'Slug',
  techSlugHint: 'The short name an agent calls the skill by.',
  techRevision: 'Version number',
  techDigest: 'SHA-256 checksum',
  techDigestHint:
    'Proves the text hasn’t changed since the version was published. Pins are checked against it.',
  techSkillId: 'Skill ID',
  techTags: 'Tags',
  techFrontmatter: 'Properties in the file',
  bindingUnknownTarget: 'Not in your lists',
  bindingBehind: 'Version {{latest}} is available',
  bindingUpdate: 'Update to version {{latest}}',
  bindingRemoveLabel: 'Unpin from “{{name}}”',
  bindingAddTitle: 'Pin to an agent or routine',
  bindingAddHint:
    'A pinned skill is always added and keeps the chosen version until you update the pin. This works for routines and for agents that run in Rox; agents on Cursor or your own machine don’t read pins.',
  bindingIgnored:
    'This pin has no effect: only routines and agents that run in Rox read pinned skills.',
  bindingChooseAgent: 'Choose an agent',
  bindingChooseRoutine: 'Choose a routine',
  bindingNoneAgent: 'No agent that runs in Rox is left to pin it to.',
  bindingNoneRoutine: 'You have no routines left to pin it to.',
  bindingEnterId: 'Enter an ID instead',
  bindingPickFromList: 'Pick from the list',
  bindingTargetsError:
    'Unable to load your agents and routines. You can still enter an ID.',
  bindingUnnamedRoutine: 'Untitled routine',
  scopePersonalOption: 'Only me',
  scopeTeamOption: 'My team',
  fieldTeamLabel: 'Team',
  fieldTeamPlaceholder: 'Choose a team',
  fieldTeamNone:
    'You are not in a team yet, so the skill can only be personal.',
  fieldSlugHint:
    'A short Latin name agents call the skill by. Leave it empty to use “{{slug}}”.',
  fieldSlugHintEmpty:
    'A short name of Latin letters, digits and hyphens that agents call the skill by. It is made from the title when left empty.',
  fieldSlugRequired:
    'This title has no Latin letters or digits to build a slug from. Enter one.',
  fieldDescriptionHint: 'Rox reads it to decide when to use the skill.',
  fieldTagsHint: 'Separate with commas.',
  fieldMarkdownHint:
    'Plain text with Markdown: “# ” starts a heading, “- ” a list item, **two asterisks** make bold, `backticks` mark names of tools and code.',
  writeTab: 'Text',
  previewTab: 'Preview',
  previewEmpty: 'Write the instructions to preview them.',
  forkOriginalNote:
    'The copy takes the original instructions, unchanged. You can edit them before saving.',
  editNote:
    'Saving publishes a new version. Pinned agents and routines stay on theirs until you update the pin.',
  copyTitle: '{{title}} (copy)',
};

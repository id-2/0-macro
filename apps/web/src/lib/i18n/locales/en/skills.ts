export default {
  title: 'Skills',
  subtitle:
    'Versioned instructions, runtime toggles, and digest-pinned bindings for agents and routines.',
  loading: 'Loading Skills...',
  loadError: 'Unable to load skills right now.',
  saveError: 'Unable to save skill changes.',
  toggleError: 'Unable to update skill runtime state.',
  bindingError: 'Unable to update target binding.',
  retry: 'Retry',
  backToCatalog: 'Back to catalog',

  tabsLabel: 'Filter skills',
  tabAll: 'All',
  tabEnabled: 'Enabled',
  tabStarter: 'Starter',
  tabPersonal: 'Personal',
  tabTeam: 'Team',

  searchPlaceholder: 'Search skills by title, slug, tag, or description...',
  actionNewSkill: '+ New Skill',
  actionForkStarter: 'Fork Starter Skill',
  actionForkSkill: 'Fork Skill',
  actionNewRevision: 'Publish Revision',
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

  revisionBadge: 'v{{version}}',
  bindingsCount: {
    one: '{{count}} binding',
    other: '{{count}} bindings',
  },

  emptyTitle: 'No matching skills',
  emptyDescription:
    'Adjust your filter or create a new skill from scratch or from a starter template.',

  inspectorEmptyTitle: 'Select a skill to inspect',
  inspectorEmptyDescription:
    'Review formatted instructions, immutable SHA-256 revisions, and pinned agent or routine bindings.',
  sectionInstructions: 'Instructions',
  sectionRevisions: 'Revision History',
  sectionBindings: 'Target Bindings',

  forkedFromBadge: 'Forked skill',
  copyDigestLabel: 'Copy SHA-256 digest',
  revisionMeta: 'Published by {{author}}',

  bindingsEmpty:
    'No agents, routines, or teammates have pinned this skill yet.',
  bindingTargetKindLabel: 'Target type',
  bindingTargetIdLabel: 'Target ID or slug',
  bindingTargetIdPlaceholder: 'agent-researcher or routine-daily-brief',
  bindingRevisionLabel: 'Pinned revision',
  bindingRevisionLatest: 'Latest (v{{version}})',
  bindingAddButton: 'Pin Binding',
  bindingRemoveButton: 'Unbind',
  targetAgent: 'Agent',
  targetRoutine: 'Routine',
  targetTeammate: 'Teammate',

  dialogCreateTitle: 'New Skill',
  dialogForkTitle: 'Fork Starter Skill',
  dialogEditTitle: 'Publish New Skill Revision',
  fieldScopeLabel: 'Ownership scope',
  fieldTeamIdLabel: 'Team UUID',
  fieldTeamIdPlaceholder: '00000000-0000-0000-0000-000000000000',
  fieldTitleLabel: 'Title',
  fieldTitlePlaceholder: 'Customer Escalation Triage',
  fieldSlugLabel: 'Slug (optional)',
  fieldSlugPlaceholder: 'customer-escalation-triage',
  fieldDescriptionLabel: 'Short description',
  fieldDescriptionPlaceholder: 'When and how agents should apply this skill.',
  fieldTagsLabel: 'Tags (comma-separated)',
  fieldTagsPlaceholder: 'support, triage, escalations',
  fieldMarkdownLabel: 'Skill instructions (Markdown)',
  fieldMarkdownPlaceholder:
    '# Goal\nDescribe step-by-step instructions for the agent...',
};

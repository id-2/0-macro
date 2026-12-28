/** @vitest-environment jsdom */
import { chooseSelectOption } from '@app/features/settings/tests/select-helpers';
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import type { KbBootstrapResponse } from '@service-storage/generated/schemas/kbBootstrapResponse';
import { cleanup, render, screen } from '@solidjs/testing-library';
import userEvent from '@testing-library/user-event';
import { createSignal } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest';
import type { KbDialogState } from '../context/KbContext';
import type { KbGroupLike } from '../core/kb-organization';
import type { KbScope } from '../queries/use-kb';
import { KbClassifyPanel } from './KbClassifyPanel';
import {
  KbNavigationTree,
  type KbNavigationTreeModel,
} from './KbNavigationTree';
import { KbReplicantsControl } from './KbReplicantsControl';
import { KbRichPreview } from './KbRichPreview';
import {
  KbSmartRulesManager,
  type KbSmartRuleViewItem,
} from './KbSmartRulesManager';

const originalCreateObjectUrl = URL.createObjectURL;
const originalRevokeObjectUrl = URL.revokeObjectURL;

beforeAll(() => {
  setInterfaceLanguage('en');
});

afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});

beforeEach(() => {
  let nextBlobId = 0;
  URL.createObjectURL = () => {
    nextBlobId += 1;
    return `blob:kb-test-${nextBlobId}`;
  };
  URL.revokeObjectURL = () => {};
});

afterEach(() => {
  cleanup();
  URL.createObjectURL = originalCreateObjectUrl;
  URL.revokeObjectURL = originalRevokeObjectUrl;
});

const SAMPLE_GROUPS: readonly KbGroupLike[] = [
  {
    projectId: 'grp-arch',
    kbDatabaseId: 'db-1',
    parentProjectId: 'proj-root-1',
    name: 'Architecture',
    isInboxGroup: false,
    recordCount: 3,
  },
  {
    projectId: 'grp-sub-storage',
    kbDatabaseId: 'db-1',
    parentProjectId: 'grp-arch',
    name: 'Storage',
    isInboxGroup: false,
    recordCount: 1,
  },
  {
    projectId: 'grp-ops',
    kbDatabaseId: 'db-1',
    parentProjectId: 'proj-root-1',
    name: 'Operations',
    isInboxGroup: false,
    recordCount: 2,
  },
];

describe('KbRichPreview', () => {
  it('renders native PDF object/iframe preview and Download original link when blob bytes are available', () => {
    const pdfBytes = new TextEncoder().encode(
      '%PDF-1.4\n1 0 obj\n<<>>\nendobj'
    );
    render(() => (
      <KbRichPreview
        recordId="rec-pdf-1"
        fileName="Architecture-Spec.pdf"
        fileType="pdf"
        mimeType="application/pdf"
        uploaded={true}
        extractedText="Extracted PDF fallback summary"
        blobBytes={pdfBytes}
      />
    ));

    const pdfObject = screen.getByTestId('kb-preview-pdf-object');
    expect(pdfObject.getAttribute('type')).toBe('application/pdf');
    expect(pdfObject.getAttribute('data')).toBe('blob:kb-test-1');

    const downloadLink = screen.getByTestId('kb-download-original-link');
    expect(downloadLink.getAttribute('href')).toBe('blob:kb-test-1');
    expect(downloadLink.getAttribute('download')).toBe('Architecture-Spec.pdf');
    expect(downloadLink.textContent).toContain('Download original');
  });

  it('renders inline image preview with Download original link for uploaded PNG/JPEG records', () => {
    const pngBytes = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
    render(() => (
      <KbRichPreview
        recordId="rec-img-1"
        fileName="diagram.png"
        fileType="png"
        mimeType="image/png"
        uploaded={true}
        extractedText=""
        blobBytes={pngBytes}
      />
    ));

    const image = screen.getByTestId('kb-preview-image');
    expect(image.getAttribute('src')).toBe('blob:kb-test-1');
    expect(image.getAttribute('alt')).toBe('diagram.png');
    expect(
      screen.getByTestId('kb-download-original-link').getAttribute('download')
    ).toBe('diagram.png');
  });

  it('renders formatted Markdown with headings, code blocks, and clickable rox://kb/<id> links', async () => {
    const user = userEvent.setup();
    const openedRecords: string[] = [];
    const md = [
      '# Storage Architecture',
      '',
      'Cross-reference [Hexagonal ADR](rox://kb/doc_adr_42) for ports.',
      '',
      '```rust',
      'pub trait KbBlobStore {}',
      '```',
    ].join('\n');

    render(() => (
      <KbRichPreview
        recordId="rec-md-1"
        fileName="storage.md"
        fileType="md"
        mimeType="text/markdown"
        uploaded={false}
        extractedText={md}
        onOpenKbRecord={(id) => openedRecords.push(id)}
      />
    ));

    const article = screen.getByTestId('kb-preview-markdown');
    expect(
      screen.getByRole('heading', { level: 1, name: 'Storage Architecture' })
    ).toBeTruthy();
    expect(article.textContent).toContain('pub trait KbBlobStore {}');

    const kbLinkButton = screen.getByTestId('kb-md-link-doc_adr_42');
    expect(kbLinkButton.textContent).toContain('Hexagonal ADR');
    await user.click(kbLinkButton);
    expect(openedRecords).toEqual(['doc_adr_42']);
  });

  it('falls back cleanly to <pre> extracted plain text when unuploaded or plain text', () => {
    render(() => (
      <KbRichPreview
        recordId="rec-txt-1"
        fileName="notes.txt"
        fileType="txt"
        uploaded={false}
        extractedText="Plain extracted text fallback"
      />
    ));

    const pre = screen.getByTestId('kb-preview-plain-text');
    expect(pre.tagName).toBe('PRE');
    expect(pre.textContent).toBe('Plain extracted text fallback');
    expect(screen.queryByTestId('kb-download-original-link')).toBeNull();
  });
});

describe('KbNavigationTree subgroups, database-wide tags, and Smart Rules entrypoints', () => {
  it('triggers subgroup creation with parentGroupId, opens Smart Rules, and displays database-wide tags with counts', async () => {
    const user = userEvent.setup();
    const now = '2026-12-21T00:00:00Z';
    const boot: KbBootstrapResponse = {
      defaultDatabaseId: 'db-1',
      inboxCount: 3,
      databases: [
        {
          id: 'db-1',
          userId: 'user-1',
          teamId: null,
          rootProjectId: 'proj-root-1',
          name: 'Research Vault',
          description: '',
          isDefaultInbox: true,
          createdAt: now,
          updatedAt: now,
        },
      ],
      groups: [
        {
          projectId: 'grp-arch',
          kbDatabaseId: 'db-1',
          parentProjectId: 'proj-root-1',
          name: 'Architecture',
          isInboxGroup: false,
          icon: null,
          recordCount: 5,
          createdAt: now,
          updatedAt: now,
        },
      ],
      smartGroups: [],
    };

    const [scope, setScope] = createSignal<KbScope>({ kind: 'inbox' });
    const [dialog, setDialog] = createSignal<KbDialogState>({ kind: 'closed' });

    const model: KbNavigationTreeModel = {
      scope,
      selectScope: setScope,
      setMobileNavOpen: () => {},
      setDialog,
      bootstrapData: () => boot,
      activeDatabaseId: () => 'db-1',
      visibleTags: () => [
        { name: 'architecture', count: 14 },
        { name: 'embeddings', count: 6 },
      ],
    };

    render(() => <KbNavigationTree model={model} />);

    // Database-wide tags show full database counts beyond a single loaded page
    expect(
      screen.getByTestId('kb-nav-tag-count-architecture').textContent
    ).toBe('14');
    expect(screen.getByTestId('kb-nav-tag-count-embeddings').textContent).toBe(
      '6'
    );

    await user.click(screen.getByTestId('kb-nav-tag-embeddings'));
    expect(scope()).toEqual({ kind: 'tag', tagName: 'embeddings' });

    // Clicking `+` on a Group row passes parentGroupId and parentGroupName
    await user.click(screen.getByTestId('kb-new-subgroup-grp-arch'));
    expect(dialog()).toEqual({
      kind: 'new-group',
      databaseId: 'db-1',
      parentGroupId: 'grp-arch',
      parentGroupName: 'Architecture',
    });

    // Clicking Smart Rules opens smart-rules dialog for that database
    await user.click(screen.getByTestId('kb-smart-rules-btn-db-1'));
    expect(dialog()).toEqual({
      kind: 'smart-rules',
      databaseId: 'db-1',
    });
  });
});

describe('KbReplicantsControl & KbClassifyPanel', () => {
  it('displays Replicant badge, adds a new replicant group, and removes an existing replicant', async () => {
    const user = userEvent.setup();
    const [replicants, setReplicants] = createSignal<string[]>([
      'grp-sub-storage',
    ]);
    const revealed: string[] = [];

    render(() => (
      <KbReplicantsControl
        databaseId="db-1"
        primaryGroupId="grp-arch"
        replicantGroupIds={replicants()}
        groups={SAMPLE_GROUPS}
        onAddReplicant={(gid) => setReplicants((prev) => [...prev, gid])}
        onRemoveReplicant={(gid) =>
          setReplicants((prev) => prev.filter((id) => id !== gid))
        }
        onRevealGroup={(gid) => revealed.push(gid)}
      />
    ));

    expect(screen.getByTestId('kb-replicant-badge').textContent).toBe(
      'Replicant'
    );
    expect(
      screen.getByTestId('kb-replicant-chip-grp-sub-storage').textContent
    ).toContain('Architecture / Storage');

    // Primary group ('grp-arch') and already-replicated ('grp-sub-storage') are excluded from target selector,
    // leaving 'grp-ops' ('Operations') selected for replication.
    await user.click(screen.getByTestId('kb-replicate-group-btn'));
    expect(replicants()).toEqual(['grp-sub-storage', 'grp-ops']);

    await user.click(screen.getByTestId('kb-remove-replicant-grp-sub-storage'));
    expect(replicants()).toEqual(['grp-ops']);
  });

  it('runs Classify and applies suggested Move, Replicate, and Tag actions with one click', async () => {
    const user = userEvent.setup();
    const [loaded, setLoaded] = createSignal(false);
    const moved: string[] = [];
    const replicated: string[] = [];
    const tagged: string[] = [];

    render(() => (
      <KbClassifyPanel
        hasLoaded={loaded()}
        suggestedGroups={
          loaded()
            ? [
                {
                  groupId: 'grp-arch',
                  groupName: 'Architecture',
                  score: 0.91,
                  reasons: ['vector_similarity', 'lexical_overlap'],
                },
              ]
            : []
        }
        suggestedTags={
          loaded()
            ? [
                {
                  optionId: 'opt-1',
                  name: 'hexagonal',
                  color: null,
                  score: 0.87,
                },
              ]
            : []
        }
        onRunClassify={() => setLoaded(true)}
        onMoveToGroup={(gid) => moved.push(gid)}
        onReplicateToGroup={(gid) => replicated.push(gid)}
        onApplyTag={(tag) => tagged.push(tag)}
      />
    ));

    await user.click(screen.getByTestId('kb-classify-btn'));

    expect(
      screen.getByTestId('kb-classify-group-grp-arch').textContent
    ).toContain('91%');
    await user.click(screen.getByTestId('kb-classify-move-grp-arch'));
    expect(moved).toEqual(['grp-arch']);

    await user.click(screen.getByTestId('kb-classify-replicate-grp-arch'));
    expect(replicated).toEqual(['grp-arch']);

    await user.click(screen.getByTestId('kb-classify-tag-hexagonal'));
    expect(tagged).toEqual(['hexagonal']);
  });
});

describe('KbSmartRulesManager', () => {
  it('creates on_import / on_tag Smart Rules, toggles enabled state, runs rules manually, and deletes rules', async () => {
    const user = userEvent.setup();
    const [rules, setRules] = createSignal<KbSmartRuleViewItem[]>([]);
    const executedIds: string[] = [];

    render(() => (
      <KbSmartRulesManager
        databaseId="db-1"
        databaseName="Research Vault"
        groups={SAMPLE_GROUPS}
        routines={[]}
        rules={rules()}
        onCreateRule={(draft) => {
          setRules((prev) => [
            ...prev,
            {
              id: `rule-${prev.length + 1}`,
              databaseId: draft.databaseId,
              name: draft.name,
              enabled: draft.enabled,
              triggerKind: draft.triggerKind,
              filterQuery: draft.filterQuery,
              actions: draft.actions,
            },
          ]);
        }}
        onToggleRule={(ruleId, enabled) => {
          setRules((prev) =>
            prev.map((r) => (r.id === ruleId ? { ...r, enabled } : r))
          );
        }}
        onRunRule={(ruleId) => {
          executedIds.push(ruleId);
        }}
        onDeleteRule={(ruleId) => {
          setRules((prev) => prev.filter((r) => r.id !== ruleId));
        }}
      />
    ));

    expect(screen.getByTestId('kb-smart-rules-empty')).toBeTruthy();

    await user.type(
      screen.getByTestId('kb-smart-rule-name-input'),
      'Auto-replicate PDFs'
    );
    await user.click(screen.getByTestId('kb-smart-rule-trigger-on_tag'));
    await user.type(
      screen.getByTestId('kb-smart-rule-filter-input'),
      'type:pdf tag:research'
    );
    await user.type(
      screen.getByTestId('kb-smart-rule-tags-input'),
      'reviewed, indexed'
    );
    await user.click(
      screen.getByTestId('kb-smart-rule-group-action-replicate_to_group')
    );
    chooseSelectOption(
      screen.getByTestId('kb-smart-rule-target-group-select'),
      'Operations'
    );
    await user.click(screen.getByTestId('kb-smart-rule-create-submit'));

    expect(rules()).toHaveLength(1);
    expect(rules()[0]).toEqual({
      id: 'rule-1',
      databaseId: 'db-1',
      name: 'Auto-replicate PDFs',
      enabled: true,
      triggerKind: 'on_tag',
      filterQuery: 'type:pdf tag:research',
      actions: [
        { kind: 'add_tags', tags: ['reviewed', 'indexed'] },
        { kind: 'replicate_to_group', groupId: 'grp-ops' },
      ],
    });

    await user.click(screen.getByTestId('kb-run-smart-rule-rule-1'));
    expect(executedIds).toEqual(['rule-1']);

    await user.click(screen.getByTestId('kb-toggle-smart-rule-rule-1'));
    expect(rules()[0]?.enabled).toBe(false);

    await user.click(screen.getByTestId('kb-delete-smart-rule-rule-1'));
    expect(rules()).toHaveLength(0);
  });

  it('sends the chosen interval only for scheduled rules', async () => {
    const user = userEvent.setup();
    const drafts: Parameters<
      Parameters<typeof KbSmartRulesManager>[0]['onCreateRule']
    >[0][] = [];

    render(() => (
      <KbSmartRulesManager
        databaseId="db-1"
        groups={SAMPLE_GROUPS}
        routines={[]}
        rules={[]}
        onCreateRule={(draft) => {
          drafts.push(draft);
        }}
        onToggleRule={() => {}}
        onRunRule={() => {}}
        onDeleteRule={() => {}}
      />
    ));

    expect(screen.queryByTestId('kb-smart-rule-interval-10080')).toBeNull();
    await user.type(
      screen.getByTestId('kb-smart-rule-name-input'),
      'Weekly sweep'
    );
    await user.click(screen.getByTestId('kb-smart-rule-trigger-scheduled'));
    await user.click(screen.getByTestId('kb-smart-rule-interval-10080'));
    await user.type(screen.getByTestId('kb-smart-rule-tags-input'), 'swept');
    await user.click(screen.getByTestId('kb-smart-rule-create-submit'));

    await user.type(screen.getByTestId('kb-smart-rule-name-input'), 'Manual');
    await user.click(screen.getByTestId('kb-smart-rule-trigger-manual'));
    await user.type(screen.getByTestId('kb-smart-rule-tags-input'), 'manual');
    await user.click(screen.getByTestId('kb-smart-rule-create-submit'));

    expect(
      drafts.map((d) => [d.triggerKind, d.scheduleIntervalMinutes])
    ).toEqual([
      ['scheduled', 10080],
      ['manual', undefined],
    ]);
  });

  it('creates a rule that only starts a routine and names the routine in the list', async () => {
    const user = userEvent.setup();
    const [rules, setRules] = createSignal<KbSmartRuleViewItem[]>([]);

    render(() => (
      <KbSmartRulesManager
        databaseId="db-1"
        groups={SAMPLE_GROUPS}
        routines={[
          { id: 'routine-1', name: 'Invoice digest' },
          { id: 'routine-2', name: 'Weekly review' },
        ]}
        rules={rules()}
        onCreateRule={(draft) => {
          setRules((prev) => [
            ...prev,
            {
              id: `rule-${prev.length + 1}`,
              databaseId: draft.databaseId,
              name: draft.name,
              enabled: draft.enabled,
              triggerKind: draft.triggerKind,
              filterQuery: draft.filterQuery,
              actions: draft.actions,
            },
          ]);
        }}
        onToggleRule={() => {}}
        onRunRule={() => {}}
        onDeleteRule={() => {}}
      />
    ));

    await user.type(
      screen.getByTestId('kb-smart-rule-name-input'),
      'Digest invoices'
    );
    await user.type(
      screen.getByTestId('kb-smart-rule-filter-input'),
      'invoice'
    );
    chooseSelectOption(
      screen.getByTestId('kb-smart-rule-routine-select'),
      'Invoice digest'
    );
    await user.click(screen.getByTestId('kb-smart-rule-create-submit'));

    expect(rules()[0]?.actions).toEqual([
      { kind: 'run_routine', routineId: 'routine-1' },
    ]);
    expect(
      screen.getByTestId('kb-smart-rule-row-rule-1').textContent
    ).toContain('Invoice digest');
  });
});

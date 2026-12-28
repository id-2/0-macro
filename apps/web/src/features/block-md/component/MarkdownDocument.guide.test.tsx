import { t } from '@app/lib/i18n';
import { render } from '@solidjs/testing-library';
import type { JSX, ParentProps } from 'solid-js';
import { onMount } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const mounts = vi.hoisted(() => ({ notebook: 0 }));
const pane = vi.hoisted(() => ({ width: 1400 }));

vi.mock('./Notebook', () => ({
  Notebook: () => {
    onMount(() => {
      mounts.notebook += 1;
    });
    return <div data-testid="notebook" />;
  },
}));
vi.mock('./BlockNotes', () => ({
  MarginReader: (props: ParentProps<{ guide?: boolean }>) => (
    <div data-testid="margin" data-guide={String(!!props.guide)}>
      {props.children}
    </div>
  ),
}));
vi.mock('./BlockOutline', () => ({
  BlockOutline: (props: {
    split?: boolean;
    requestedView?: { name: string };
  }) => (
    <div data-testid="plan" data-split={String(!!props.split)}>
      {props.requestedView?.name}
    </div>
  ),
  WorkspaceConnection: {
    Provider: (props: ParentProps) => props.children,
  },
}));
vi.mock('@solidjs/router', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@solidjs/router')>()),
  useSearchParams: () => [{}, () => {}],
}));
vi.mock('./RecoveredListEdits', () => ({ ListEditRecovery: () => null }));
vi.mock('../guide/GuideNavigation', () => ({
  GuideNavigation: (props: { folderId: string }) => (
    <nav data-testid="guide-navigation" data-folder={props.folderId} />
  ),
}));
vi.mock('../guide/GuidePager', () => ({
  GuidePager: () => <div data-testid="guide-pager" />,
}));
vi.mock('../history/HistoryContext', () => ({
  useHistory: () => ({ isOpen: () => false }),
}));
vi.mock('@app/observability/flow', () => ({
  useFlow: () => ({ span: undefined }),
  TraceFlow: (props: ParentProps) => props.children,
}));
vi.mock('@core/context/user', () => ({
  useIsAuthenticated: () => () => true,
  useUserId: () => () => 'reader',
}));
vi.mock('@core/mobile/isMobile', () => ({ isMobile: () => false }));
vi.mock('@rox-one/collaboration/collab/manager', () => ({
  createLoroManager: () => ({ doc: {} }),
}));
vi.mock('@rox-one/collaboration/collab/snapshot-store', () => ({
  IDBSnapshotStore: class {},
  LORO_SNAPSHOT_DB_NAME: 'snapshots',
}));
vi.mock('@rox-one/collaboration/collab/wal', () => ({
  BrowserWALStore: class {},
  LORO_WAL_DB_NAME: 'wal',
}));
vi.mock('@solid-primitives/resize-observer', () => ({
  createElementSize: () => ({
    get width() {
      return pane.width;
    },
    height: 800,
  }),
}));
vi.mock('@core/component/ScrollArea', () => ({
  ScrollArea: {
    Root: (props: ParentProps<{ style?: JSX.CSSProperties }>) => (
      <div data-testid="scroll" style={props.style}>
        {props.children}
      </div>
    ),
    Viewport: (
      props: ParentProps<{ ref?: (element: HTMLDivElement) => void }>
    ) => <div ref={props.ref}>{props.children}</div>,
    Scrollbar: () => null,
  },
}));
vi.mock('@app/components/discussion/page-jump-button', () => ({
  PageJumpButton: () => null,
}));
vi.mock('@ui', () => ({
  Button: (props: { onClick?: () => void; 'aria-label'?: string }) => (
    <button
      type="button"
      aria-label={props['aria-label']}
      onClick={() => props.onClick?.()}
    />
  ),
}));

import { createEditor } from 'lexical';
import { blockViewParams } from '../block-view-link';
import { MarkdownDocumentProvider } from '../context/markdown-document-context';
import { createMarkdownDocumentState } from '../context/markdown-document-state';
import { setMarkdownGuideMode } from '../guide-mode';
import type { MarkdownDocumentKind } from '../types';
import { MarkdownDocumentContent } from './MarkdownDocument';

function renderDocument(
  kind: MarkdownDocumentKind = 'document',
  state = createMarkdownDocumentState()
) {
  const element = document.createElement('div');
  return render(() => (
    <MarkdownDocumentProvider
      context={{
        documentId: () => 'chapter',
        kind: () => kind,
        documentSource: () => ({ type: 'loading' }),
        permissions: {
          canComment: () => true,
          canEdit: () => true,
          isOwner: () => false,
        },
        persistedName: () => 'Chapter',
        fallbackName: () => 'Chapter',
        state,
        element: () => element,
      }}
    >
      <MarkdownDocumentContent account={undefined} bookFolderId="book" />
    </MarkdownDocumentProvider>
  ));
}

beforeEach(() => {
  mounts.notebook = 0;
  pane.width = 1400;
  setMarkdownGuideMode(false);
});

afterEach(() => setMarkdownGuideMode(false));

it('toggles guide mode around the same mounted editor', () => {
  const view = renderDocument();
  const notebook = view.getByTestId('notebook');
  const scroll = view.getByTestId('scroll');
  expect(view.queryByTestId('guide-navigation')).toBeNull();

  setMarkdownGuideMode(true);

  expect(view.getByTestId('guide-navigation').dataset.folder).toBe('book');
  expect(view.getByTestId('guide-pager')).toBeTruthy();
  expect(view.getByTestId('margin').dataset.guide).toBe('true');
  expect(scroll.style.marginLeft).toBe('248px');

  setMarkdownGuideMode(false);

  expect(view.queryByTestId('guide-navigation')).toBeNull();
  expect(scroll.style.marginLeft).toBe('');
  expect(view.getByTestId('notebook')).toBe(notebook);
  expect(view.getByTestId('scroll')).toBe(scroll);
  expect(mounts.notebook).toBe(1);
});

it('opens the contents over the text from a button in a narrow pane', () => {
  pane.width = 900;
  setMarkdownGuideMode(true);
  const view = renderDocument();

  expect(view.queryByTestId('guide-navigation')).toBeNull();
  expect(view.getByTestId('scroll').style.marginLeft).toBe('');

  view
    .getByRole('button', { name: t('markdownEditor.guideOpenNavigation') })
    .click();

  expect(view.getByTestId('guide-navigation')).toBeTruthy();
});

it('keeps tasks in their own layout', () => {
  setMarkdownGuideMode(true);
  const view = renderDocument('task');

  expect(view.queryByTestId('guide-navigation')).toBeNull();
  expect(
    view.queryByRole('button', {
      name: t('markdownEditor.guideOpenNavigation'),
    })
  ).toBeNull();
});

it('opens the plan over the whole pane on the saved view a link names', () => {
  const state = createMarkdownDocumentState();
  const view = renderDocument('document', state);
  state.editor.setMd({ editor: createEditor() });

  state.params.navigate(blockViewParams('another', 'Tasks'));
  expect(view.queryByTestId('plan')).toBeNull();

  state.params.navigate(blockViewParams('chapter', 'Tasks'));
  expect(view.getByTestId('plan').textContent).toBe('Tasks');
  expect(view.getByTestId('plan').dataset.split).toBe('false');
});

import { t } from '@app/lib/i18n';
import {
  attachDocumentPresence,
  type DocumentPeer,
} from '@core/component/LexicalMarkdown/collaboration/workspace-presence';
import { SyncSourceStatus } from '@rox-one/collaboration/collab/source';
import { createEditor } from 'lexical';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, describe, expect, it } from 'vitest';
import { AI_AUTHOR_PREFIX } from '../history/utils';
import { WorkspaceConnection, WorkspacePresence } from './WorkspacePresence';

describe('WorkspacePresence', () => {
  let cleanups: Array<() => void> = [];

  afterEach(() => {
    for (const fn of cleanups.reverse()) fn();
    cleanups = [];
    document.body.innerHTML = '';
  });

  function mountPresence(
    initialStatus: SyncSourceStatus | undefined,
    initialPeers: DocumentPeer[]
  ) {
    const container = document.createElement('div');
    document.body.appendChild(container);
    const editor = createEditor({});
    const [status, setStatus] = createSignal<SyncSourceStatus | undefined>(
      initialStatus
    );
    const [peers, setPeers] = createSignal<DocumentPeer[]>(initialPeers);
    const dispose = render(() => {
      attachDocumentPresence(editor, peers);
      return (
        <WorkspaceConnection.Provider value={status}>
          <WorkspacePresence editor={editor} />
        </WorkspaceConnection.Provider>
      );
    }, container);
    cleanups.push(() => {
      dispose();
      container.remove();
    });
    return { container, setStatus, setPeers };
  }

  it('renders separate flex element children for status, people, agents and the participant toggle without bare text nodes', () => {
    const { container, setPeers } = mountPresence(SyncSourceStatus.Connected, [
      { user: { userId: 'alice' }, selection: null },
      { user: { userId: 'alice' }, selection: null },
      { user: { userId: 'bob' }, selection: null },
      { user: { userId: `${AI_AUTHOR_PREFIX}alice` }, selection: null },
      { user: { userId: 'Planner (AI)' }, selection: null },
      { user: { userId: undefined }, selection: null },
    ]);

    const row = container.querySelector('div')!;
    expect(row).toBeTruthy();
    const textNodes = [...row.childNodes].filter(
      (node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim()
    );
    expect(textNodes).toHaveLength(0);
    expect(row.children).toHaveLength(4);
    expect(row.children[0].getAttribute('role')).toBe('status');
    expect(row.children[0].textContent).toBe(t('markdownEditor.wsLive'));
    expect(row.children[1].tagName).toBe('SPAN');
    expect(row.children[1].textContent).toBe(
      t('markdownEditor.wsPeople', { count: 2 })
    );
    expect(row.children[2].tagName).toBe('SPAN');
    expect(row.children[2].textContent).toBe(
      t('markdownEditor.wsAgents', { count: 2 })
    );

    expect(row.children[3].getAttribute('aria-expanded')).toBe('false');

    // Zero count hides respective badge while preserving element separation.
    setPeers([{ user: { userId: 'alice' }, selection: null }]);
    expect(row.children).toHaveLength(3);
    expect(row.children[1].textContent).toBe(
      t('markdownEditor.wsPeople', { count: 1 })
    );
  });

  it('lists who reads, who edits and what the agent does when expanded', () => {
    const { container, setPeers } = mountPresence(SyncSourceStatus.Connected, [
      { user: { userId: 'alice' }, selection: null, activity: 'reading' },
      { user: { userId: 'bob' }, selection: null, activity: 'editing' },
      {
        user: { userId: 'Planner (AI)' },
        selection: null,
        activity: 'editing',
      },
    ]);
    const toggle = container.querySelector('button')!;
    expect(container.querySelector('ul')).toBeNull();

    toggle.click();
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    const rows = () =>
      [...container.querySelectorAll('li')].map((row) =>
        [...row.querySelectorAll('span')].map((span) => span.textContent)
      );
    expect(rows()).toEqual([
      ['', 'alice', t('markdownEditor.wsReading')],
      ['', 'bob', t('markdownEditor.wsEditing')],
      ['', 'Planner (AI)', t('markdownEditor.wsEditing')],
    ]);

    // The agent waits for its next edit while the reader opens a comment.
    setPeers([
      { user: { userId: 'alice' }, selection: null, activity: 'commenting' },
      { user: { userId: 'bob' }, selection: null, activity: 'editing' },
      {
        user: { userId: 'Planner (AI)' },
        selection: null,
        activity: 'thinking',
      },
    ]);
    expect(rows()).toEqual([
      ['', 'alice', t('markdownEditor.wsCommenting')],
      ['', 'bob', t('markdownEditor.wsEditing')],
      ['', 'Planner (AI)', t('markdownEditor.wsThinking')],
    ]);

    toggle.click();
    expect(container.querySelector('ul')).toBeNull();
  });

  it('hides peer counts while connecting or offline and renders nothing when source is undefined', () => {
    const { container, setStatus } = mountPresence(
      SyncSourceStatus.Connecting,
      [
        { user: { userId: 'alice' }, selection: null },
        { user: { userId: 'Planner (AI)' }, selection: null },
      ]
    );

    expect(container.querySelector('[role="status"]')?.textContent).toBe(
      t('markdownEditor.wsConnecting')
    );
    expect(container.querySelector('div')?.children).toHaveLength(1);

    setStatus(SyncSourceStatus.Disconnected);
    expect(container.querySelector('[role="status"]')?.textContent).toBe(
      t('markdownEditor.wsOffline')
    );
    expect(container.querySelector('div')?.children).toHaveLength(1);

    setStatus(undefined);
    expect(container.querySelector('div')).toBeNull();
  });
});

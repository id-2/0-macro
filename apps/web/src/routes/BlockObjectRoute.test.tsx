/**
 * @vitest-environment jsdom
 */

import { err, ok } from 'neverthrow';
import type { JSX } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const OBJECT_ID = '019f148f-2a38-7f56-8944-ee118e48d27c';

const mocks = vi.hoisted(() => ({
  authenticated: true as boolean | undefined,
  getDocumentObject: vi.fn(),
  navigate: vi.fn(),
}));

vi.mock('@core/auth', () => ({
  useIsAuthenticated: () => () => mocks.authenticated,
}));

vi.mock('@service-storage/client', () => ({
  storageServiceClient: { getDocumentObject: mocks.getDocumentObject },
}));

vi.mock('@solidjs/router', () => ({
  Navigate: (props: { href: string }) => {
    mocks.navigate(props.href, { replace: true });
    return null;
  },
  useNavigate: () => mocks.navigate,
}));

vi.mock('@ui', () => ({
  Button: (props: { children: JSX.Element; onClick?: () => void }) => (
    <button onClick={props.onClick}>{props.children}</button>
  ),
}));

import { BlockObjectRoute } from './BlockObjectRoute';

let dispose: (() => void) | undefined;

function renderRoute() {
  const container = document.createElement('div');
  document.body.appendChild(container);
  const disposeRender = render(
    () => <BlockObjectRoute objectId={OBJECT_ID} />,
    container
  );
  dispose = () => {
    disposeRender();
    container.remove();
  };
  return container;
}

beforeEach(() => {
  mocks.authenticated = true;
  mocks.navigate.mockReset();
  mocks.getDocumentObject.mockReset();
  sessionStorage.clear();
});

afterEach(() => dispose?.());

describe('BlockObjectRoute', () => {
  it('opens the document that holds the block now, at the block', async () => {
    mocks.getDocumentObject.mockResolvedValue(
      ok({
        objectId: OBJECT_ID,
        documentId: 'doc-2',
        nodeId: 'V1StGXR8_Z5',
        kind: 'paragraph',
      })
    );
    renderRoute();
    await vi.waitFor(() =>
      expect(mocks.navigate).toHaveBeenCalledWith(
        '/md/doc-2?node_id=V1StGXR8_Z5',
        { replace: true }
      )
    );
    expect(mocks.getDocumentObject).toHaveBeenCalledWith({
      objectId: OBJECT_ID,
    });
  });

  it('shows a missing block when the link cannot be resolved', async () => {
    mocks.getDocumentObject.mockResolvedValue(
      err([{ code: 'NOT_FOUND', message: 'not found' }])
    );
    const container = renderRoute();
    await vi.waitFor(() =>
      expect(container.textContent).toContain('Block not found')
    );
    expect(mocks.navigate).not.toHaveBeenCalled();
  });

  it('sends a signed-out visitor to log in and back, without resolving', () => {
    mocks.authenticated = false;
    renderRoute();
    expect(mocks.navigate).toHaveBeenCalledWith('/login', { replace: true });
    expect(mocks.getDocumentObject).not.toHaveBeenCalled();
  });
});

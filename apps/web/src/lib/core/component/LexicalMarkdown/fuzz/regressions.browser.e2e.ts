/**
 * Bugs the fuzzer found, as fixed scenarios. Each waits for the other
 * person's edit to reach the typist before checking, so they do not depend on
 * delivery timing.
 */

import { expect, test } from '@playwright/test';
import { LoroText } from 'loro-crdt';
import { END_MARKER, markerOf, openPeers } from './harness';
import { IMMEDIATE_DELIVERY, Relay } from './relay';

test('the caret after a line break stays there when someone else edits', async ({
  browser,
}) => {
  const relay = new Relay(IMMEDIATE_DELIVERY);
  const { peers, close } = await openPeers(
    browser,
    relay,
    'line-break-caret',
    2
  );
  const [alice, bob] = peers;

  await alice.page.keyboard.type('abc');
  await alice.page.keyboard.press('Shift+Enter');
  await bob.page.keyboard.type('x');
  await expect
    .poll(() => alice.api.evaluate((api) => api.editorMarkdown()))
    .toContain('Peer B:x');
  await alice.page.keyboard.type('xyz');

  await expect
    .poll(() => alice.api.evaluate((api) => api.blocks()[0]))
    .toEqual({ type: 'p', text: 'Peer A:abc\nxyz' });
  await close();
});

test('the caret on a new line of a code block stays there when someone else edits', async ({
  browser,
}) => {
  const relay = new Relay(IMMEDIATE_DELIVERY);
  const { peers, close } = await openPeers(
    browser,
    relay,
    'code-line-caret',
    2
  );
  const [alice, bob] = peers;

  await alice.page.keyboard.press('Enter');
  await alice.page.keyboard.type('```');
  await alice.page.keyboard.press('Enter');
  await alice.page.keyboard.type('abc');
  await alice.page.keyboard.press('Enter');
  await bob.page.keyboard.type('x');
  await expect
    .poll(() => alice.api.evaluate((api) => api.editorMarkdown()))
    .toContain('Peer B:x');
  await alice.page.keyboard.type('xyz');

  await expect
    .poll(() => alice.api.evaluate((api) => api.blocks()[1]))
    .toEqual({ type: 'code', text: 'abc\nxyz' });
  await close();
});

test('one undo takes back a word typed while someone else was typing', async ({
  browser,
}) => {
  const relay = new Relay(IMMEDIATE_DELIVERY);
  const { peers, close } = await openPeers(browser, relay, 'busy-undo', 2);
  const [alice, bob] = peers;

  const bobTyping = (async () => {
    for (let i = 0; i < 10; i++)
      await bob.page.keyboard.type('bob ', { delay: 15 });
  })();
  await alice.page.keyboard.type('hello world', { delay: 30 });
  await bobTyping;
  await expect
    .poll(() => alice.api.evaluate((api) => api.editorMarkdown()))
    .toContain(`Peer B:${'bob '.repeat(10)}`);
  await alice.page.keyboard.press('ControlOrMeta+z');

  await expect
    .poll(() => alice.api.evaluate((api) => api.blocks()[0]))
    .toEqual({ type: 'p', text: 'Peer A:' });
  await close();
});

test('undo and redo keep the version when two people first edit an unstamped note', async ({
  browser,
}) => {
  const relay = new (class extends Relay {
    seedOpCount = 0;

    override initialize(snapshot: string) {
      super.initialize(snapshot);
      this.seedOpCount = this.doc.opCount();
    }
  })(IMMEDIATE_DELIVERY);
  const { peers, close } = await openPeers(
    browser,
    relay,
    'first-edit-undo',
    2
  );
  const [alice, bob] = peers;
  const markdown = (aliceText = '', bobText = '') =>
    [
      `${markerOf(alice.name)}${aliceText}`,
      `${markerOf(bob.name)}${bobText}`,
      END_MARKER,
    ].join('\n\n');

  const expectSaved = async (expected: string, version?: number) => {
    await expect
      .poll(async () => {
        await relay.deliver(0);
        const root = relay.doc.getMap('root').toJSON();
        const [saved, ...editors] = await Promise.all([
          alice.api.evaluate(
            (api, json) => api.toMarkdown(json),
            JSON.stringify({ root })
          ),
          ...peers.map(({ api }) =>
            api.evaluate((api) => api.editorMarkdown())
          ),
        ]);
        return { saved, editors, version: root.$?.documentMetadata?.version };
      })
      .toEqual({ saved: expected, editors: [expected, expected], version });
  };

  try {
    await expectSaved(markdown());
    expect(relay.doc.opCount()).toBe(relay.seedOpCount);

    // Waiting for delivery must not put Alice's next keys outside the undo window.
    const typingTime = new Date();
    await Promise.all(
      peers.map(({ page }) => page.clock.setFixedTime(typingTime))
    );

    // Bob must write against the same unstamped snapshot, not Alice's edit.
    relay.hold(bob.name);
    await alice.page.keyboard.type('hel');
    await expect
      .poll(() => alice.api.evaluate((api) => api.loroMarkdown()))
      .toBe(markdown('hel'));
    await bob.page.keyboard.type('bob');
    await expect
      .poll(() => bob.api.evaluate((api) => api.loroMarkdown()))
      .toBe(markdown('', 'bob'));
    relay.release(bob.name);
    await expect
      .poll(() => alice.api.evaluate((api) => api.editorMarkdown()))
      .toBe(markdown('hel', 'bob'));

    await alice.page.keyboard.type('lo');
    await expectSaved(markdown('hello', 'bob'), 11);

    await alice.page.keyboard.press('ControlOrMeta+z');
    await expectSaved(markdown('', 'bob'), 11);

    await alice.page.keyboard.press('ControlOrMeta+Shift+z');
    await expectSaved(markdown('hello', 'bob'), 11);
  } finally {
    await close();
  }
});

test('flushing during a remote edit leaves an unstamped note unchanged locally', async ({
  browser,
}) => {
  const relay = new Relay(IMMEDIATE_DELIVERY);
  const { peers, close } = await openPeers(
    browser,
    relay,
    'flush-during-remote-edit',
    1
  );
  const [alice] = peers;
  const { doc } = relay;

  try {
    const text = doc.getByPath('root/children/0/children/0/text');
    if (!(text instanceof LoroText))
      throw new Error('expected the first paragraph to contain Loro text');
    const from = doc.oplogVersion();
    text.insert(text.length, 'remote edit');
    const bytes = Buffer.from(doc.export({ mode: 'update', from })).toString(
      'base64'
    );
    const remoteOps = doc.opCount();
    const remoteRoot = doc.getMap('root').toJSON();
    expect(remoteRoot.$?.documentMetadata?.version).toBeUndefined();

    const ack = await alice.api.evaluate((api, bytes) => {
      // Queue the import, then flush before the editor reconciles that import.
      api.deliver({ type: 'update', bytes });
      return api.flush();
    }, bytes);
    expect(ack).toBe(true);

    const firstLine = `${markerOf(alice.name)}remote edit`;
    await expect
      .poll(() =>
        alice.api.evaluate((api) => ({
          visible: api.editorMarkdown(),
          stored: JSON.parse(api.loroJson()).root,
        }))
      )
      .toEqual({
        visible: `${firstLine}\n\n${END_MARKER}`,
        stored: remoteRoot,
      });
    await relay.deliver(0);
    expect(doc.opCount()).toBe(remoteOps);
    expect(text.toString()).toBe(firstLine);
  } finally {
    await close();
  }
});

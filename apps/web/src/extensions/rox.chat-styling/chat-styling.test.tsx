import {
  createTestHost,
  type ExtensionManifest,
} from '@macro-inc/extension-sdk/testing';
import { describe, expect, it } from 'vitest';
import mod, { activeListenerCount, stylingController } from './index';
import prevMod from './previous/index';
import prevManifest from './previous/rox-extension.json';
import manifest from './rox-extension.json';
import {
  buildSlotMap,
  ChatStylingController,
  ChatStylingError,
  normalizeChatStylingSettings,
  validateSlotMap,
} from './styling';

describe('B20 rox.chat-styling', () => {
  it('acceptance §9: applies Rox token-only styling on macro-light & macro-dark while preserving composer text, focus, caret, and DOM node', () => {
    const chatRoot = document.createElement('div');
    const composer = document.createElement('textarea');
    composer.value = 'draft 42';
    chatRoot.appendChild(composer);
    document.body.appendChild(chatRoot);

    try {
      composer.focus();
      composer.setSelectionRange(5, 5);
      const originalNode = composer;

      const ctrl = new ChatStylingController();
      for (const theme of ['macro-light', 'macro-dark'] as const) {
        chatRoot.setAttribute('data-theme', theme);
        const sOn = normalizeChatStylingSettings({
          'user-bubbles': true,
          composer: 'raised',
        });
        const slotsOn = ctrl.apply(chatRoot, sOn);
        expect(slotsOn['message-bg']).toBe('var(--rox-message)');
        expect(slotsOn['composer-bg']).toBe('var(--rox-surface-1)');
        expect(
          chatRoot.style.getPropertyValue('--rox-chat-slot-message-bg')
        ).toBe('var(--rox-message)');

        // Switch userBubbles off and back on
        const sOff = normalizeChatStylingSettings({
          'user-bubbles': false,
          composer: 'raised',
        });
        ctrl.apply(chatRoot, sOff);
        expect(chatRoot.getAttribute('data-rox-user-bubbles')).toBe('off');
        ctrl.apply(chatRoot, sOn);
        expect(chatRoot.getAttribute('data-rox-user-bubbles')).toBe('on');

        // Composer DOM node, draft text, focus, and caret position 5 preserved!
        expect(chatRoot.querySelector('textarea')).toBe(originalNode);
        expect(composer.value).toBe('draft 42');
        expect(document.activeElement).toBe(composer);
        expect(composer.selectionStart).toBe(5);
      }

      ctrl.remove();
    } finally {
      chatRoot.remove();
    }
  });

  it('negative: invalid settings fall back to defaults, literal color or unknown slot rejected with VARIANT_INVALID, reduced motion disables animations', () => {
    const normalized = normalizeChatStylingSettings(
      { composer: 'tray<script>', 'tool-rows': 7, unknownKey: true },
      false
    );
    expect(normalized.composer).toBe('raised');
    expect(normalized.toolRows).toBe('surface');
    expect(normalized.workIndicator).toBe('grid');

    // Reduced motion disables shimmer and indicator animation
    const reduced = normalizeChatStylingSettings(
      { 'label-shimmer': true, 'work-indicator': 'grid' },
      true
    );
    expect(reduced.labelShimmer).toBe(false);
    expect(reduced.workIndicator).toBe('rox');

    // Literal color rejected
    expect(() => validateSlotMap({ 'message-bg': '#ff0000' })).toThrowError(
      ChatStylingError
    );
    try {
      validateSlotMap({ 'message-bg': '#ff0000' });
    } catch (e) {
      expect((e as ChatStylingError).code).toBe('VARIANT_INVALID');
    }

    // Undeclared slot rejected
    expect(() =>
      validateSlotMap({ 'unknown-slot': 'var(--rox-surface-0)' })
    ).toThrowError(ChatStylingError);

    // Every generated slot passes validator
    const valid = buildSlotMap(normalized);
    expect(Object.keys(valid).length).toBeGreaterThan(0);
  });

  it('cleanup & diagnose: disabling removes all attributes/style vars, restores stock look while keeping composer draft/focus, 0.1.0 rollback works', async () => {
    const chatRoot = document.createElement('div');
    const composer = document.createElement('textarea');
    composer.value = 'draft 42';
    chatRoot.appendChild(composer);
    document.body.appendChild(chatRoot);

    try {
      composer.focus();
      const stockAttrCount = chatRoot.attributes.length;
      const th = createTestHost({
        manifest: manifest as unknown as ExtensionManifest,
        module: mod,
      });
      await th.activate();
      expect(th.registrations().panel).toBe(1);
      expect(activeListenerCount()).toBe(1);

      // Diagnose when unmounted vs mounted
      expect(await mod.diagnose!({} as never)).toEqual([
        { code: 'variant_unmounted', messageKey: 'diag_variant_unmounted' },
      ]);
      stylingController.apply(chatRoot, normalizeChatStylingSettings({}));
      expect(await mod.diagnose!({} as never)).toEqual([]);
      expect(chatRoot.hasAttribute('data-rox-chat-styling')).toBe(true);

      // Disable extension -> 0 attributes, 0 custom properties, 0 registrations, 0 listeners, draft & focus intact
      await th.deactivate();
      expect(chatRoot.attributes.length).toBe(stockAttrCount);
      expect(
        chatRoot.style.getPropertyValue('--rox-chat-slot-message-bg')
      ).toBe('');
      expect(composer.value).toBe('draft 42');
      expect(document.activeElement).toBe(composer);
      expect(activeListenerCount()).toBe(0);
      expect(Object.values(th.registrations()).every((n) => n === 0)).toBe(
        true
      );

      // Rollback 0.1.0
      const thPrev = createTestHost({
        manifest: prevManifest as unknown as ExtensionManifest,
        module: prevMod,
      });
      await thPrev.activate();
      expect(thPrev.registrations().panel).toBe(1);
      await thPrev.deactivate();
      expect(Object.values(thPrev.registrations()).every((n) => n === 0)).toBe(
        true
      );
    } finally {
      chatRoot.remove();
    }
  });
});

import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import { TemplateGallery } from './template-gallery';
import { DECK_TEMPLATES, loadTemplateDeck } from './templates';

const t = (key: string) => key;

describe('deck templates', () => {
  it('lists every vendored MIT template with a loadable deck', async () => {
    expect(DECK_TEMPLATES).toHaveLength(32);
    expect(new Set(DECK_TEMPLATES.map((template) => template.id)).size).toBe(
      32
    );
    for (const template of DECK_TEMPLATES) {
      expect(template.license).toBe('MIT');
      expect(template.colors.length).toBeGreaterThan(0);
      expect(await loadTemplateDeck(template.id)).toMatch(/<\/html>\s*$/i);
    }
    expect(await loadTemplateDeck('missing')).toBeUndefined();
  }, 60_000);
});

describe('TemplateGallery', () => {
  it('previews the chosen template sandboxed and hands it on once', async () => {
    const onPick = vi.fn();
    const coral = DECK_TEMPLATES.find(
      (template) => template.id === 'zhangzara-coral'
    );
    const view = render(() => <TemplateGallery t={t} onPick={onPick} />);
    const use = view.getByRole('button', {
      name: 'gallery_use',
    }) as HTMLButtonElement;
    expect(use.disabled).toBe(true);

    fireEvent.click(view.getByText('Coral'));
    const frame = await waitFor(() => {
      const element = view.container.querySelector('iframe');
      expect(element).not.toBeNull();
      return element as HTMLIFrameElement;
    });
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
    expect(frame.getAttribute('srcdoc')).toContain('Content-Security-Policy');

    await waitFor(() => expect(use.disabled).toBe(false));
    fireEvent.click(use);
    fireEvent.click(use);
    expect(onPick).toHaveBeenCalledTimes(1);
    expect(onPick).toHaveBeenCalledWith({
      templateId: coral?.id,
      name: 'Coral',
      html: await loadTemplateDeck('zhangzara-coral'),
    });
  }, 60_000);
});

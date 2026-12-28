/**
 * @vitest-environment jsdom
 */

import { setInterfaceLanguage } from '@app/lib/i18n';
import { render, screen } from '@solidjs/testing-library';
import { beforeAll, describe, expect, it } from 'vitest';
import {
  MediaLoadingPlaceholder,
  mediaFileNameFromUrl,
} from './MediaLoadingPlaceholder';

// The default language is Russian; these tests read the English text.
beforeAll(() => setInterfaceLanguage('en'));

describe('MediaLoadingPlaceholder', () => {
  it('reserves a 16:9 card and names the file that is still loading', () => {
    render(() => (
      <MediaLoadingPlaceholder kind="image" label="walkthrough.png" />
    ));
    const card = screen.getByRole('status', {
      name: 'Loading walkthrough.png',
    });
    const frame = card.closest('[data-media-loading]');
    expect(frame?.getAttribute('data-media-loading')).toBe('image');
    expect(frame?.className).toContain('aspect-video');
    expect(screen.getByText('walkthrough.png')).toBeTruthy();
  });

  it('falls back to Image or Video when the file has no name', () => {
    const view = render(() => <MediaLoadingPlaceholder kind="video" />);
    expect(screen.getByRole('status', { name: 'Loading Video' })).toBeTruthy();
    expect(screen.getByText('Video')).toBeTruthy();

    view.unmount();
    render(() => <MediaLoadingPlaceholder kind="image" label="  " />);
    expect(screen.getByRole('status', { name: 'Loading Image' })).toBeTruthy();
  });
});

describe('mediaFileNameFromUrl', () => {
  it('keeps a file name and drops opaque ids', () => {
    expect(mediaFileNameFromUrl('https://files.rox.one/walkthrough.mp4')).toBe(
      'walkthrough.mp4'
    );
    expect(
      mediaFileNameFromUrl(
        'https://static-file-service-dev.rox.one/file/499fcf96-b38f-4660-9994-8b6a7da58f13'
      )
    ).toBeUndefined();
    expect(mediaFileNameFromUrl('not a url')).toBeUndefined();
  });
});

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { desktopAppLink } from '@core/auth/desktop-app-link';
import { describe, expect, it } from 'vitest';

const native = (path: string) =>
  readFileSync(resolve(__dirname, '../../../tauri', path), 'utf8');

const plistSchemes = (plist: string) => {
  const list = plist.match(
    /<key>CFBundleURLSchemes<\/key>\s*<array>([\s\S]*?)<\/array>/
  )?.[1];
  return [...(list ?? '').matchAll(/<string>(.*?)<\/string>/g)].map(
    ([, scheme]) => scheme
  );
};

/** iOS and the desktop refuse a link whose scheme the app does not register. */
describe('links that open the app', () => {
  it.each([
    'src-tauri/Info.ios.plist',
    'src-tauri/gen/apple/app_iOS/Info.plist',
  ])('the iOS share extension uses a scheme in %s', (plist) => {
    const scheme = native(
      'src-tauri/gen/apple/ShareExtension/ShareViewController.swift'
    ).match(/appURLScheme = "(.*?)"/)?.[1];

    expect(plistSchemes(native(plist))).toContain(scheme);
  });

  it.each(['src-tauri/tauri.conf.json', 'desktop-cef/tauri.conf.json'])(
    'desktop links use a scheme in %s',
    (config) => {
      const { schemes } = JSON.parse(native(config)).plugins['deep-link']
        .desktop;

      expect(schemes).toContain(
        new URL(desktopAppLink('/login')).protocol.slice(0, -1)
      );
    }
  );
});

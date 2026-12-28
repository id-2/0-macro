/**
 * A deep link the desktop app opens at `path`, such as `rox:///login`. Uses
 * the one scheme the desktop builds register (`schemes` in both desktop
 * `tauri.conf.json` files); a link with any other scheme never reaches the app.
 * The empty host matters: `rox://login` would parse `login` as the host.
 */
export function desktopAppLink(path: `/${string}`): string {
  return `rox://${path}`;
}

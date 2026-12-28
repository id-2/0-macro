import { roxPalettes } from '@core/rox-activity/palettes';
import { makePersisted } from '@solid-primitives/storage';
import { createSignal } from 'solid-js';
import { currentThemeId, liveThemeMode } from './themeSignals';

type Palette = (typeof roxPalettes)[number];
type MarkChoice = {
  palette: string;
  motion: 'hover' | 'loop' | 'static';
  x: Palette['x'] | 'auto';
};

// Store names, not positions in the palette list. Updating the artwork or
// changing the order of the picker must not change an explicit selection.
const automatic: MarkChoice = {
  palette: 'material',
  motion: 'hover',
  x: 'auto',
};

function readChoice(value: string): MarkChoice {
  const data: unknown = JSON.parse(value);
  if (!data || typeof data !== 'object') return automatic;
  const palette = 'palette' in data ? data.palette : null;
  const motion = 'motion' in data ? data.motion : null;
  const x = 'x' in data ? data.x : null;
  return {
    palette:
      palette === 'material'
        ? 'material'
        : (roxPalettes.find((p) => p.name === palette)?.name ?? 'auto'),
    motion: motion === 'loop' || motion === 'static' ? motion : 'hover',
    x: x === 19 || x === 86 || x === 113 || x === 117 ? x : 'auto',
  };
}

export const [roxMarkChoice, setRoxMarkChoice] = makePersisted(
  createSignal<MarkChoice>(automatic),
  { name: 'rox-live-mark', deserialize: readChoice }
);

const matches = new Map<string, Palette['name']>([
  ['Lapis', 'Index'],
  ['Moon', 'Meter'],
  ['Flora', 'Orbit'],
  ['Spirit', 'Analog'],
  ['Ember', 'Echo'],
  ['Void', 'Modular'],
  ['lime', 'Terminal'],
  ['pine-forest', 'Modular'],
  ['tropic', 'Terminal'],
  ['berry-mix', 'Orbit'],
  ['indigo', 'Northwest'],
  ['snow', 'Vector'],
  ['jade', 'Signal'],
  ['mint-chocolate', 'Signal'],
  ['saffron', 'Relay'],
  ['graphite', 'Index'],
  ['obsidian', 'Meter'],
  ['raspberry-velvet', 'Echo'],
  ['lagoon', 'Aperture'],
  ['deep-ocean', 'Aperture'],
  ['sea-glass', 'Aperture'],
  ['plum', 'Analog'],
  ['flamingo', 'Orbit'],
  ['contrast-blue-yellow', 'Northwest'],
  ['contrast-blue-orange', 'Northwest'],
]);

export function automaticRoxPalette() {
  const key = currentThemeId().replace(/^rox-(.+)-(?:dark|light)$/, '$1');
  return (
    matches.get(key) ?? (liveThemeMode() === 'light' ? 'Vector' : 'Signal')
  );
}

export function roxMarkPreferences() {
  const { palette: choice, motion, x } = roxMarkChoice();
  const name =
    choice === 'material'
      ? 'Index'
      : choice === 'auto'
        ? automaticRoxPalette()
        : choice;
  const selected = roxPalettes.findIndex((p) => p.name === name);
  const palette =
    selected >= 0
      ? selected
      : roxPalettes.findIndex((p) => p.name === automaticRoxPalette());
  return { palette, motion, x: x === 'auto' ? roxPalettes[palette].x : x };
}

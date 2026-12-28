import { t } from '@app/lib/i18n';
import { RoxMark } from '@core/component/RoxMark';
import {
  durationOf,
  glyphs,
  isPreset,
  presetNames,
  presets,
  type Step,
} from '@core/identity/flow';
import { contour, effects, glyph, type Glyph } from '@core/identity/geometry';
import {
  loadingFlow,
  markMaterial,
  reflections,
  setLoadingFlow,
} from '@core/identity/material';
import { pen } from '@core/identity/motion';
import { startFileDownload } from '@core/util/createFileDownload';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { ok } from 'neverthrow';
import { createMemo, createSignal, Index, Show } from 'solid-js';
import { SettingsSelect } from './settings-select';

const symbols: Record<Glyph, () => string> = {
  play: () => '▷ Play',
  triangle: () => `△ ${t('appearance.roxTriangle')}`,
  r: () => 'R',
  square: () => `□ ${t('appearance.roxSquare')}`,
  oval: () => `⬭ ${t('appearance.roxOval')}`,
  plus: () => `+ ${t('appearance.roxPlus')}`,
  x: () => 'X',
  arrow: () => `↖ ${t('appearance.roxNorthWest')}`,
  o: () => 'O',
  up: () => `↑ ${t('appearance.roxUp')}`,
  northeast: () => `↗ ${t('appearance.roxNorthEast')}`,
  right: () => `→ ${t('appearance.roxRight')}`,
  southeast: () => `↘ ${t('appearance.roxSouthEast')}`,
  down: () => `↓ ${t('appearance.roxDown')}`,
  southwest: () => `↙ ${t('appearance.roxSouthWest')}`,
  left: () => `← ${t('appearance.roxLeft')}`,
  squircle: () => `▢ ${t('appearance.roxSquircle')}`,
  diamond: () => `◇ ${t('appearance.roxDiamond')}`,
  eye: () => `◉ ${t('appearance.roxEye')}`,
};
const effectOptions = [
  'Shear', 'Shake', 'Pinch', 'Lift', 'Swerve', 'Spin', 'Rock', 'Flip',
  'Orbit', 'Split', 'Lens', 'Vortex', 'Wave', 'Arch', 'Ring', 'Curl',
  'Fold', 'Draw', 'Pulse', 'Switch', 'R → O', 'O → X', 'X → R', 'Cascade',
  'Scissor', 'Contract', 'Square', 'Diamond', 'Plus', 'Play', 'Hexagon',
  'Eight', 'Tilt', 'Reverse', 'Relay', 'Fan', 'Pivot', 'Iris', 'Flux',
  'Surge', 'Slide', 'Echo', 'Blink', 'Ribbon', 'Spread', 'Accordion',
  'Hourglass', 'Chevron', 'Brackets', 'Window', 'Petals', 'Heart', 'Leaf',
  'Star', 'Spiral', 'Knot', ...effects,
].map((name, i) => ({ id: String(i), name: `${i + 1} · ${name}` }));

function downloadSteps(steps: Step[]) {
  const project = JSON.stringify({
    format: 'rox-one',
    version: 4,
    material: markMaterial(),
    reflections: reflections(),
    steps,
  }, null, 2);
  const blob = new Blob([project], { type: 'application/json' });
  const name = 'rox-liquid-glass.json';
  fireAndForget(
    startFileDownload({ id: name, name, load: async () => ok({ blob }) }),
    'rox-motion'
  );
}

export function RoxFlowEditor(props: { onEdit: () => void }) {
  const symbolOptions = createMemo(() =>
    glyphs.map((g) => ({ id: String(glyph[g]), name: symbols[g]() }))
  );
  const [cursor, setCursor] = createSignal(0);
  const steps = () => loadingFlow()?.steps ?? presets.Play;
  const index = () => Math.min(cursor(), steps().length - 1);
  const current = () => steps()[index()];
  const selected = createMemo(() => {
    const value = JSON.stringify(steps());
    return presetNames.find((key) => JSON.stringify(presets[key]) === value);
  });

  function save(next: Step[], at: number) {
    if (next.length < 1 || next.length > 40) return;
    props.onEdit();
    setLoadingFlow({
      format: 'rox-one',
      version: 4,
      steps: next,
      material: undefined,
      reflections: undefined,
    });
    setCursor(Math.min(at, next.length - 1));
  }
  function edit(patch: Partial<Step>) {
    const next = steps().slice();
    next[index()] = { ...current(), ...patch };
    save(next, index());
  }
  function move(by: number) {
    const next = steps().slice();
    const at = index() + by;
    if (!next[at]) return;
    next.splice(at, 0, ...next.splice(index(), 1));
    save(next, at);
  }
  function timing(key: 'hold' | 'move', input: HTMLInputElement) {
    const ms = input.valueAsNumber;
    if (Number.isFinite(ms) && input.validity.valid) edit({ [key]: ms / 1000 });
    input.value = String(Math.round(current()[key] * 1000));
  }
  return (
    <div class="flex flex-col gap-3 p-3 min-w-0">
      <div class="flex flex-wrap gap-3 items-center">
        <RoxMark size={56} state="loading" class="shrink-0" />
        <div class="flex-1 min-w-32">
          <SettingsSelect
            label={t('appearance.roxPreset')}
            value={selected()}
            placeholder={t('appearance.roxCustom')}
            options={presetNames.map((id) => ({
              id,
              name: `${id} · ${(durationOf(presets[id]) / 1000).toFixed(2)} s`,
            }))}
            onChange={(key) => {
              if (isPreset(key)) save(presets[key], 0);
            }}
          />
        </div>
        <Button variant="ghost" onClick={() => downloadSteps(steps())}>
          {t('appearance.roxJson')}
        </Button>
      </div>
      <details>
        <summary class="cursor-pointer text-sm">
          {t('appearance.roxEdit')} · {steps().length} · {(durationOf(steps()) / 1000).toFixed(2)} s
        </summary>
        <div class="flex flex-wrap gap-1.5 my-3">
          <Index each={steps()}>
            {(step, i) => (
              <button
                type="button"
                class="size-9 rounded-medium border border-edge aria-pressed:border-accent aria-pressed:bg-accent/10"
                aria-pressed={index() === i}
                aria-label={`${t('appearance.roxStep')} ${i + 1} · ${symbols[glyphs[step().symbol]]()}`}
                onClick={() => setCursor(i)}
              >
                <svg viewBox="0 0 100 100" fill="none" stroke="currentColor" aria-hidden="true">
                  <path
                    d={contour(glyphs[step().symbol], glyphs[step().symbol], 0, 1)}
                    stroke-width={pen} stroke-linecap="round" stroke-linejoin="round"
                  />
                </svg>
              </button>
            )}
          </Index>
        </div>
        <div class="grid grid-cols-2 gap-2 text-xs">
          <div class="min-w-0">
            {t('appearance.roxSymbol')}
            <SettingsSelect
              label={t('appearance.roxSymbol')}
              options={symbolOptions()}
              value={String(current().symbol)}
              onChange={(value) => edit({ symbol: Number(value) })}
            />
          </div>
          <div class="min-w-0">
            {t('appearance.roxEffect')}
            <SettingsSelect
              label={t('appearance.roxEffect')}
              options={effectOptions}
              value={String(current().fx)}
              onChange={(value) => edit({ fx: Number(value) })}
            />
          </div>
          <Index each={['hold', 'move'] as const}>
            {(key) => (
              <label class="min-w-0">
                {key() === 'hold' ? t('appearance.roxHold') : t('appearance.roxMove')}
                <input
                  class="settings-input w-full"
                  type="number"
                  min={key() === 'hold' ? 0 : 100}
                  max={key() === 'hold' ? 30000 : 10000}
                  step="1"
                  value={Math.round(current()[key()] * 1000)}
                  onChange={(event) => timing(key(), event.currentTarget)}
                />
              </label>
            )}
          </Index>
        </div>
        <div class="flex flex-wrap gap-2 mt-3 items-center">
          <button type="button" class="size-9 rounded-medium border border-edge disabled:opacity-40"
            aria-label={t('appearance.roxBack')} disabled={index() === 0} onClick={() => move(-1)}>←</button>
          <button type="button" class="size-9 rounded-medium border border-edge disabled:opacity-40"
            aria-label={t('appearance.roxNext')} disabled={index() === steps().length - 1} onClick={() => move(1)}>→</button>
          <Show when={steps().length < 40}>
            <Button variant="ghost" onClick={() => {
              const next = steps().slice();
              next.splice(index() + 1, 0, { ...current(), symbol: glyph.play });
              save(next, index() + 1);
            }}>
              {t('appearance.roxAdd')}
            </Button>
          </Show>
          <Show when={steps().length > 1}>
            <Button variant="ghost" onClick={() => save(steps().filter((_, i) => i !== index()), index())}>
              {t('appearance.roxDelete')}
            </Button>
          </Show>
        </div>
      </details>
    </div>
  );
}

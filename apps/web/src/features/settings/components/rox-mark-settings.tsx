import { t } from '@app/lib/i18n';
import { RoxLiveMark } from '@core/component/RoxLiveMark';
import { roxPalettes } from '@core/rox-activity/palettes';
import {
  automaticRoxPalette,
  roxMarkChoice,
  roxMarkPreferences,
  setRoxMarkChoice,
} from '@theme/signals/rox-mark';
import { createMemo } from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from '../primitives';
import { RoxMaterialSettings } from './rox-material-settings';
import { SettingsSelect } from './settings-select';

const crosses = [
  { id: '19', name: '019 · Rail' },
  { id: '86', name: '086 · Radial' },
  { id: '113', name: '113 · Subtract' },
  { id: '117', name: '117 · Hardware' },
];

export function RoxMarkSettings() {
  const current = createMemo(() => roxPalettes[roxMarkPreferences().palette]);
  const paletteOptions = createMemo(() => [
    { id: 'material', name: t('appearance.roxMaterial') },
    {
      id: 'auto',
      name: t('appearance.roxAuto', { value: automaticRoxPalette() }),
    },
    ...roxPalettes.map((p) => ({ id: p.name, name: p.name })),
  ]);
  const crossOptions = createMemo(() => [
    {
      id: 'auto',
      name: t('appearance.roxAuto', {
        value: String(current().x).padStart(3, '0'),
      }),
    },
    ...crosses,
  ]);
  const motionOptions = createMemo(() => [
    { id: 'hover', name: t('appearance.roxHover') },
    { id: 'loop', name: t('appearance.roxLoop') },
    { id: 'static', name: t('appearance.roxStatic') },
  ]);
  return (
    <SettingsSection
      target="rox-live-mark"
      title={t('appearance.roxMark')}
      description={t('appearance.roxMarkHint')}
      actions={<RoxLiveMark size={48} />}
    >
      <SettingsCard class="@container">
        <RoxMaterialSettings />
        <SettingsRow label={t('appearance.roxPalette')} stackOnNarrow>
          <SettingsSelect
            label={t('appearance.roxPalette')}
            class="min-w-0 w-full @[460px]:w-56"
            value={roxMarkChoice().palette}
            onChange={(palette) =>
              setRoxMarkChoice((prev) => ({ ...prev, palette }))
            }
            options={paletteOptions()}
          />
        </SettingsRow>
        <SettingsRow label={t('appearance.roxCross')} stackOnNarrow>
          <SettingsSelect
            label={t('appearance.roxCross')}
            class="min-w-0 w-full @[460px]:w-56"
            value={String(roxMarkChoice().x)}
            onChange={(id) => {
              const x = Number(id);
              setRoxMarkChoice((prev) => ({
                ...prev,
                x: x === 19 || x === 86 || x === 113 || x === 117 ? x : 'auto',
              }));
            }}
            options={crossOptions()}
          />
        </SettingsRow>
        <SettingsRow label={t('appearance.roxMotion')} stackOnNarrow>
          <SettingsSelect
            label={t('appearance.roxMotion')}
            class="min-w-0 w-full @[460px]:w-56"
            value={roxMarkChoice().motion}
            onChange={(motion) =>
              setRoxMarkChoice((prev) => ({
                ...prev,
                motion:
                  motion === 'loop' || motion === 'static' ? motion : 'hover',
              }))
            }
            options={motionOptions()}
          />
        </SettingsRow>
      </SettingsCard>
    </SettingsSection>
  );
}

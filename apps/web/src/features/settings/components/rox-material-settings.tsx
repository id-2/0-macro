import { t } from '@app/lib/i18n';
import {
  activityVisibility,
  hasActivityExtension,
  setActivityVisibility,
} from '@app/lib/tauri/ios-activity';
import { RoxMark } from '@core/component/RoxMark';
import { finishes, materials } from '@core/identity/finish';
import { readFlow } from '@core/identity/flow';
import {
  loadingFlow,
  markMaterial,
  reflections,
  setLoadingFlow,
  setMarkMaterial,
  setReflections,
} from '@core/identity/material';
import {
  isProduct,
  type Product,
  productSvg,
  products,
} from '@core/identity/products';
import { startFileDownload } from '@core/util/createFileDownload';
import { fireAndForget } from '@core/util/fireAndForget';
import { createMediaQuery } from '@solid-primitives/media';
import { Button, ToggleSwitch } from '@ui';
import { ok } from 'neverthrow';
import { createMemo, createSignal, For, onCleanup, Show } from 'solid-js';
import { SettingsRow } from '../primitives';
import { RoxFlowEditor } from './rox-flow-editor';
import { SettingsSelect } from './settings-select';

const names = {
  home: 'nav.home',
  'for-you': 'nav.forYou',
  notifications: 'nav.notifications',
  documents: 'nav.documents',
  kb: 'nav.kb',
  mail: 'nav.email',
  channels: 'nav.channels',
  tasks: 'nav.tasks',
  calendar: 'nav.calendar',
  passwords: 'appearance.roxPasswords',
  extensions: 'appearance.roxExtensions',
  agents: 'nav.agents',
  skills: 'nav.skills',
  companies: 'appearance.roxCompanies',
  contacts: 'nav.contacts',
  calls: 'nav.calls',
  reviews: 'nav.reviews',
  activity: 'nav.activity',
  'booking-links': 'appearance.roxBooking',
  external: 'nav.external',
  search: 'nav.search',
  settings: 'nav.settings',
  create: 'nav.create',
} as const;

export function RoxMaterialSettings() {
  const [invalid, setInvalid] = createSignal(false);
  let input!: HTMLInputElement;
  let revision = 0;
  onCleanup(() => {
    revision++;
  });
  async function loadFlow(file: File) {
    const token = ++revision;
    setInvalid(false);
    try {
      const flow =
        file.size <= 150000 ? readFlow(await file.text()) : undefined;
      if (token !== revision) return;
      if (!flow) {
        setInvalid(true);
        return;
      }
      if (flow.material) setMarkMaterial(flow.material);
      if (flow.reflections !== undefined) setReflections(flow.reflections);
      setLoadingFlow(flow);
    } catch {
      if (token === revision) setInvalid(true);
    }
  }
  const [product, setProduct] = createSignal<Product>();
  const [motion, setMotion] = createSignal(false);
  const list = createMemo(() => [
    { id: 'rox', name: t('appearance.roxMain') },
    ...products.map((id) => ({ id, name: t(names[id]) })),
  ]);
  const reduced = createMediaQuery('(prefers-reduced-motion: reduce)');
  const svg = createMemo(() =>
    productSvg(markMaterial(), product(), motion() && !!product())
  );
  function download() {
    const vector =
      motion() && !product()
        ? productSvg(markMaterial(), undefined, true, loadingFlow()?.steps)
        : svg();
    const blob = new Blob([vector], { type: 'image/svg+xml' });
    const name =
      ['rox', markMaterial(), product(), motion() ? 'motion' : undefined]
        .filter(Boolean)
        .join('-') + '.svg';
    fireAndForget(
      startFileDownload({ id: name, name, load: async () => ok({ blob }) }),
      'rox-icon'
    );
  }
  const flowControls = (
    <div class="flex items-center gap-2 flex-wrap">
      <input
        ref={input}
        hidden
        type="file"
        accept=".json,application/json"
        onChange={() => {
          const file = input.files?.[0];
          input.value = '';
          if (file) fireAndForget(loadFlow(file), 'rox-motion');
        }}
      />
      <Button variant="ghost" onClick={() => input.click()}>
        {t('appearance.roxImport')}
      </Button>
      <Show when={loadingFlow()}>
        <Button
          variant="ghost"
          onClick={() => {
            revision++;
            setInvalid(false);
            setLoadingFlow(undefined);
          }}
        >
          {t('appearance.roxReset')}
        </Button>
      </Show>
    </div>
  );
  return (
    <>
      <div class="grid grid-cols-3 gap-2 p-3">
        <For each={materials}>
          {(material) => (
            <button
              type="button"
              class="flex min-w-0 flex-col items-center gap-2 p-2 text-xs rounded-medium border border-edge aria-pressed:border-accent aria-pressed:bg-accent/10"
              aria-pressed={markMaterial() === material}
              aria-label={finishes[material].name}
              onClick={() => setMarkMaterial(material)}
            >
              <RoxMark size={60} material={material} />
              <span>{finishes[material].name.split(' · ').pop()}</span>
            </button>
          )}
        </For>
      </div>
      <SettingsRow
        label={t('appearance.roxLight')}
        description={t('appearance.roxLightHint')}
      >
        <ToggleSwitch
          size="md"
          aria-label={t('appearance.roxLight')}
          onChange={setReflections}
          checked={reflections()}
        />
      </SettingsRow>
      <SettingsRow
        stackOnNarrow
        label={t('appearance.roxExport')}
        description={t('appearance.roxExportHint')}
      >
        <div class="flex min-w-0 w-full @[460px]:w-64 items-center gap-2">
          <Show
            when={product()}
            fallback={
              <RoxMark
                size={44}
                class="shrink-0"
                state={motion() ? 'loading' : 'idle'}
              />
            }
          >
            <img
              width="44"
              height="44"
              alt=""
              class="shrink-0"
              src={`data:image/svg+xml,${encodeURIComponent(reduced() ? productSvg(markMaterial(), product()) : svg())}`}
            />
          </Show>
          <SettingsSelect
            label={t('appearance.roxExport')}
            options={list()}
            value={product() ?? 'rox'}
            onChange={(id) => setProduct(isProduct(id) ? id : undefined)}
          />
        </div>
      </SettingsRow>
      <SettingsRow label={t('appearance.roxSave')}>
        <div class="flex flex-wrap items-center gap-2">
          <ToggleSwitch
            size="md"
            aria-label={t('appearance.roxAnimated')}
            checked={motion()}
            onChange={setMotion}
          />
          <span class="text-xs">{t('appearance.roxAnimated')}</span>
          <Button variant="ghost" onClick={download}>
            {t('appearance.roxSvg')}
          </Button>
        </div>
      </SettingsRow>
      <SettingsRow
        stackOnNarrow
        label={t('appearance.roxFlow')}
        description={
          invalid() ? t('appearance.roxInvalid') : t('appearance.roxLiquid')
        }
      >
        {flowControls}
      </SettingsRow>
      <RoxFlowEditor
        onEdit={() => {
          revision++;
          setInvalid(false);
        }}
      />
      <Show when={hasActivityExtension()}>
        <SettingsRow
          label={t('appearance.roxPrivacy')}
          description={t('appearance.roxPrivacyHint')}
          stackOnNarrow
        >
          <SettingsSelect
            label={t('appearance.roxPrivacy')}
            class="min-w-0 w-full @[460px]:w-56"
            value={activityVisibility()}
            options={[
              { id: 'off', name: t('appearance.roxHidden') },
              { id: 'status', name: t('appearance.roxStatusOnly') },
              { id: 'numbers', name: t('appearance.roxNumbers') },
            ]}
            onChange={(v) =>
              setActivityVisibility(
                v === 'status' || v === 'numbers' ? v : 'off'
              )
            }
          />
        </SettingsRow>
      </Show>
    </>
  );
}

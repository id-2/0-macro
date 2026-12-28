import { makePersisted } from '@solid-primitives/storage';
import { createSignal } from 'solid-js';
import { isMaterial, type Material } from './finish';
import { type Flow, readFlow } from './flow';

export const [markMaterial, setMarkMaterial] = makePersisted(
  createSignal<Material>('titanium'),
  {
    name: 'rox-mark-material',
    deserialize(value) {
      const found: unknown = JSON.parse(value);
      return isMaterial(found) ? found : 'titanium';
    },
  }
);
export const [reflections, setReflections] = makePersisted(createSignal(true), {
  name: 'rox-mark-reflections',
  deserialize: (value) => value !== 'false',
});

export const [loadingFlow, setLoadingFlow] = makePersisted(
  createSignal<Flow>(),
  {
    name: 'rox-loading-flow',
    deserialize: readFlow,
  }
);

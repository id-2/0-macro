import { finishes, type Material, surface } from './finish';
import { durationOf, flowFrame, presets, type Step } from './flow';
import { initial, pen, sectionFrame, sections } from './motion';

// Keep the section's own pictogram on the seal while the shared R morphs.
// A 24-unit grid gives each glyph the same optical weight.
export const productSymbols = {
  home: 'M3 11 12 3 21 11V21H15V14H9V21H3Z',
  'for-you': 'M12 2Q12 12 22 12Q12 12 12 22Q12 12 2 12Q12 12 12 2Z',
  notifications: 'M3 17H21Q19 15 19 10A7 7 0 0 0 5 10Q5 15 3 17ZM10 21H14',
  documents: 'M5 3H14L19 8V21H5ZM14 3V8H19M9 12H15M9 16H13',
  kb: 'M2 5Q7 3 12 6Q17 3 22 5V19Q17 17 12 20Q7 17 2 19ZM12 6V20',
  mail: 'M2 5H22V19H2ZM2 6L12 14 22 6',
  channels: 'M8 3 5 21M18 3 15 21M3 9H22M2 15H21',
  tasks: 'M3 7L6 10 10 5M13 8H21M3 16L6 19 10 14M13 17H21',
  calendar: 'M3 6H21V21H3ZM8 3V8M16 3V8M3 11H21M8 16H11',
  passwords: 'M5 11H19V21H5ZM8 11V7A4 4 0 0 1 16 7V11M12 15V17',
  extensions:
    'M3 4H10A3 3 0 0 1 16 4H20V10A3 3 0 0 0 20 16V21H3V15A3 3 0 0 0 3 9Z',
  agents:
    'M4 8H20Q22 8 22 10V18Q22 20 20 20H4Q2 20 2 18V10Q2 8 4 8ZM12 3V8M8 13V15M16 13V15',
  skills: 'M14 2 4 14H11L10 22 20 10H13Z',
  companies: 'M3 21H21M5 21V3H15V21M15 10H20V21M9 8H11M9 12H11M9 16H11',
  contacts: 'M16 7A4 4 0 1 1 8 7A4 4 0 1 1 16 7ZM4 21A8 7 0 0 1 20 21Z',
  calls: 'M2 11V13M7 7V17M12 3V21M17 7V17M22 11V13',
  reviews: 'M3 4H21V17H11L6 21V17H3ZM8 10L11 13 16 8',
  activity: 'M2 12H7L10 4 14 20 17 12H22',
  'booking-links': 'M8 6H3V21H18V16M8 15 21 2M12 2H21V11',
  external: 'M14 3H4V21H14M10 12H22M17 7L22 12 17 17',
  search: 'M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10ZM15 15 21 21',
  settings:
    'M3 7H7M11 7H21M3 17H13M17 17H21M11 7A2 2 0 1 0 7 7A2 2 0 1 0 11 7M17 17A2 2 0 1 0 13 17A2 2 0 1 0 17 17',
  create: 'M12 3V21M3 12H21',
};
export type Product = keyof typeof productSymbols;
export function isProduct(key: string): key is Product {
  return Object.hasOwn(productSymbols, key);
}
export const products = Object.keys(productSymbols).filter(isProduct);

// Sample only movement. A long hold costs one pose and cannot inflate
// the SVG. Discrete frames avoid connecting mismatched control points
// when a join is reordered between neighboring transitions.
function loopAnimation(steps: Step[]) {
  const duration = durationOf(steps);
  const frames: string[] = [];
  const times: number[] = [];
  let ms = 0;
  function add(time: number) {
    frames.push(flowFrame(steps, time).path);
    times.push(time / duration);
  }
  for (const step of steps) {
    add(ms);
    const samples = Math.min(60, Math.ceil(step.move * 40));
    for (let i = 1; i < samples; i++) {
      add(ms + 1000 * (step.hold + (step.move * i) / samples));
    }
    ms += 1000 * (step.hold + step.move);
  }
  add(duration);
  return `<animate attributeName="d" calcMode="discrete" dur="${duration}ms" keyTimes="${times.join(';')}" values="${frames.join(';')}" repeatCount="indefinite"/>`;
}

export function productSvg(
  material: Material,
  product?: Product,
  moving = false,
  steps: Step[] = presets.Play
) {
  const id = 'rox';
  const color = finishes[material];
  const symbol = product ? productSymbols[product] : undefined;
  let animation = '';
  if (moving && product) {
    const track = sections[product];
    const frames = Array.from({ length: 41 }, (_, i) =>
      sectionFrame(track, i / 40)
    );
    animation = `<animate attributeName="d" dur="2.8s" values="${frames.join(';')}" repeatCount="indefinite"/>`;
  } else if (moving) {
    animation = loopAnimation(steps);
  }
  if (animation) {
    animation = `<style>.motion{display:none}@media(prefers-reduced-motion:no-preference){.motion{display:inline}.still{display:none}}</style><path class="motion" d="${initial}">${animation}</path>`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1024" height="1024" viewBox="0 0 100 100" fill="none" stroke-linecap="round" stroke-linejoin="round">
 ${surface(id, material)}
 <defs><g id="form" stroke-width="${pen}"><path class="still" d="${initial}"/>${animation}</g></defs>
 <g transform="${symbol ? 'translate(-1 -1) scale(.84)' : 'scale(1)'}">
 <use xlink:href="#form" y="2.15" stroke="#345978" opacity=".16"/>
 <use xlink:href="#form" y=".92" stroke="${color.shade}"/>
 <use xlink:href="#form" y="-.55" stroke="#FFFFFF"/>
 <use xlink:href="#form" stroke="url(#rox-metal)"/>
 </g>
 ${symbol ? `<circle cx="79" cy="79" r="16.8" fill="${color.shade}" stroke="white" stroke-width="1.35"/><path d="${symbol}" transform="translate(67 67)" stroke="#fff" stroke-width="2.25"/>` : ''}
 </svg>`;
}

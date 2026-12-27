// The website is deployed by itself. Export its one-shot animation at design
// time so there is no runtime import across the two applications.
import {writeFileSync} from 'node:fs';
import {frame, initial, introMs, tile, ink, pen} from '../../apps/web/src/lib/core/identity/motion';
const steps=60;
const samples=Array.from({length:steps+1},(_,i)=>
 frame('intro',introMs*i/steps).replace(/\d+\.\d+/g,value=>String(Math.round(Number(value)*10)/10))
);
const svg=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="192" height="192" role="img" aria-label="Rox">
  <style>.motion{display:none}@media(prefers-reduced-motion:no-preference){.motion{display:inline}.rest{display:none}}</style>
  <rect width="100" height="100" rx="21.5" fill="${tile}"/>
  <g fill="none" stroke="${ink}" stroke-linecap="round" stroke-linejoin="round" stroke-width="${pen}">
    <path class="rest" d="${initial}"/>
    <path class="motion" d="${initial}">
      <animate attributeName="d" dur="${introMs}ms" values="${samples.join(';')}"/>
    </path>
  </g>
</svg>\n`;
writeFileSync(new URL('../../apps/marketing/public/rox-intro.svg',import.meta.url),svg);

import { pen, sectionFrame, sections } from '@core/identity/motion';
import { createSignal, type JSX, onCleanup, onMount, Show } from 'solid-js';

/** Keep the selected icon set, labels, focus and unread badges in place.
 * Play one accent on activation (including keyboard clicks), never on mount. */
export function SectionMotion(props: { id?: string; children: JSX.Element }) {
  const [playing, setPlaying] = createSignal(false);
  let glyph!: HTMLSpanElement;
  let path!: SVGPathElement;
  onMount(() => {
    const control = glyph.closest('button,a,[role="button"]');
    const motion = window.matchMedia?.('(prefers-reduced-motion: reduce)');
    if (!control || typeof requestAnimationFrame === 'undefined') return;
    let request = 0;
    function stop() {
      if (request) cancelAnimationFrame(request);
      request = 0;
      glyph.style.removeProperty('opacity');
      setPlaying(false);
    }
    function play() {
      stop();
      const id = props.id;
      if (
        !id ||
        !Object.hasOwn(sections, id) ||
        motion?.matches ||
        document.hidden
      )
        return;
      setPlaying(true);
      const section = sections[id];
      const start = performance.now();
      function draw(now: number) {
        const phase = Math.max(0, (now - start) / 820);
        if (phase >= 1 || motion?.matches || document.hidden) {
          stop();
          return;
        }
        const opacity = Math.min(1, phase * 7, (1 - phase) * 7);
        path.setAttribute('d', sectionFrame(section, phase));
        path.style.opacity = String(opacity);
        glyph.style.opacity = String(1 - opacity);
        request = requestAnimationFrame(draw);
      }
      request = requestAnimationFrame(draw);
    }
    control.addEventListener('click', play);
    onCleanup(() => {
      control.removeEventListener('click', play);
      stop();
    });
  });
  return (
    <>
      <span ref={glyph} class="relative block size-full">
        {props.children}
      </span>
      <Show when={playing()}>
        <svg
          viewBox="12 12 76 76"
          aria-hidden="true"
          class="pointer-events-none absolute inset-0 size-full"
          fill="none"
          stroke="currentColor"
          stroke-width={pen}
          stroke-linejoin="round"
          stroke-linecap="round"
        >
          <path ref={path} opacity="0" />
        </svg>
      </Show>
    </>
  );
}

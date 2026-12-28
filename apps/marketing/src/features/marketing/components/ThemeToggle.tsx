import Moon from '@phosphor/moon.svg';
import Sun from '@phosphor/sun.svg';
import { createSignal, onMount } from 'solid-js';
import { choosePalette, sitePalette } from '../../setup/sitePalette';
import './theme-toggle.css';

/**
 * Switches the website between its dark and light palettes.
 * Both icons are always rendered and CSS shows the one for the palette on
 * <html>, so the prerendered light markup needs no change for a dark visitor.
 */
export function ThemeToggle() {
  // Hydration keeps the prerendered (light) attributes and skips the first
  // attribute write, so the label only follows the palette once mounted.
  const [mounted, setMounted] = createSignal(false);
  onMount(() => setMounted(true));

  const nextPalette = () => (sitePalette() === 'cream' ? 'dark' : 'cream');

  return (
    <button
      type="button"
      class="site-theme-toggle"
      aria-label={
        mounted() && nextPalette() === 'cream' ? 'Светлая тема' : 'Тёмная тема'
      }
      onClick={() => choosePalette(nextPalette())}
    >
      <Sun class="site-theme-toggle-light" aria-hidden="true" />
      <Moon class="site-theme-toggle-dark" aria-hidden="true" />
    </button>
  );
}

import { fileURLToPath } from 'node:url';
import tailwind from '@tailwindcss/vite';
import { defineConfig } from 'vite';
import solidPlugin from 'vite-plugin-solid';
import solidSvg from 'vite-plugin-solid-svg';
import wasm from 'vite-plugin-wasm';
import tsconfigPaths from 'vite-tsconfig-paths';
import { sandboxedFrameBundle } from '../../../scripts/sandboxed-frame-bundle.ts';

const directory = fileURLToPath(new URL('.', import.meta.url));
const webDirectory = fileURLToPath(new URL('../../../', import.meta.url));

/** A production build: a development one measures Solid's checks as well. */
export default defineConfig({
  root: directory,
  cacheDir: `${directory}/.vite`,
  // Opened from any folder on the machine that measures it.
  base: './',
  plugins: [
    solidPlugin(),
    solidSvg({ defaultAsComponent: true }),
    tsconfigPaths({ projects: [`${webDirectory}/tsconfig.json`] }),
    tailwind(),
    sandboxedFrameBundle({ root: webDirectory, minify: true }),
    wasm(),
  ],
  resolve: { dedupe: ['solid-js', 'loro-crdt'] },
  worker: {
    format: 'es',
    plugins: () => [
      tsconfigPaths({ projects: [`${webDirectory}/tsconfig.json`] }),
    ],
  },
  build: {
    target: 'esnext',
    outDir: `${directory}/.dist-bench`,
    emptyOutDir: true,
    reportCompressedSize: false,
  },
});

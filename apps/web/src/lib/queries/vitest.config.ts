import { fileURLToPath } from 'node:url';
import solidPlugin from 'vite-plugin-solid';
import tsconfigPaths from 'vite-tsconfig-paths';
import { defineConfig } from 'vitest/config';
import { sandboxedFrameBundleForTests } from '../../../scripts/sandboxed-frame-bundle';

export default defineConfig({
  plugins: [sandboxedFrameBundleForTests(), tsconfigPaths(), solidPlugin()],
  test: {
    environment: 'jsdom',
    setupFiles: [
      fileURLToPath(new URL('../i18n/vitest.setup.ts', import.meta.url)),
    ],
    globals: true,
    deps: {
      optimizer: {
        client: {
          include: ['solid-js', '@tanstack/solid-query', 'zod'],
        },
      },
    },
    // One native solid-js per worker; see ../core/vitest.config.ts.
    server: { deps: { external: [/[\\/]node_modules[\\/]solid-js[\\/]/] } },
  },
} as any);

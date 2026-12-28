import path from 'node:path';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import react from '@vitejs/plugin-react';
import { playwright } from '@vitest/browser-playwright';
import svgr from 'vite-plugin-svgr';
import { defineConfig } from 'vitest/config';

const chimeraRoot = path.resolve('frontend/chimera');
const browserTests = ['frontend/*/tests/**/*.browser.test.{ts,tsx,js}'];
const alias = [
  { find: '@', replacement: path.resolve(chimeraRoot, 'src') },
  { find: '@interface', replacement: path.resolve('frontend/interface/src') },
  { find: '@root', replacement: path.resolve('.') },
  {
    // The app build rewrites these too (frontend/chimera/vite.config.ts):
    // monaco-worker-manager, a monaco-yaml dependency, imports the old paths.
    find: /^monaco-editor\/esm\/vs\//,
    replacement: 'monaco-editor/',
  },
  {
    find: /^~icons\/.*$/,
    replacement: path.resolve(chimeraRoot, 'tests/icon-stub.tsx'),
  },
];

export default defineConfig({
  define: {
    IS_NIGHTLY: false,
  },
  plugins: [
    svgr({
      svgrOptions: { jsxRuntime: 'automatic', prettier: false },
      oxcOptions: {
        jsx: { runtime: 'automatic' },
      },
    }),
    paraglideVitePlugin({
      project: path.resolve(chimeraRoot, 'project.inlang'),
      outdir: path.resolve(chimeraRoot, 'src/paraglide'),
      strategy: ['custom-extension', 'baseLocale'],
    }),
  ],
  test: {
    projects: [
      {
        // Chimera's packages preserve JSX for the application build.
        oxc: { jsx: { runtime: 'automatic' } },
        resolve: { alias },
        test: {
          name: 'unit',
          environment: 'node',
          include: ['frontend/*/tests/**/*.test.{ts,tsx,js}'],
          exclude: browserTests,
          // The package publishes relative imports without extensions, which
          // Node cannot load unless Vite bundles it.
          server: { deps: { inline: [/material-color-utilities/] } },
        },
      },
      {
        plugins: [react()],
        css: { postcss: chimeraRoot },
        resolve: {
          alias,
          dedupe: ['react', 'react-dom', '@tanstack/react-query'],
        },
        optimizeDeps: {
          // A barrel loads every re-export in native ESM, including unused controls.
          // The tests do not import the workers, so a dependency only a worker
          // has would be found mid-run, and optimizing it reloads the tests.
          entries: [
            ...browserTests,
            // Load the form dependencies in the initial React optimization pass.
            'frontend/chimera/src/**/profiles/**/_modules/{subscription-url,update-option}-editor.tsx',
            // Vitest fetches the mocked manual dialog's dependencies as well.
            'frontend/chimera/src/components/setting/modules/service-manual-prompt-dialog.tsx',
            // The save-failure fixture mocks the editor, but Vite still fetches its imports.
            'frontend/chimera/src/components/profiles/{profile-monaco-viewer,read-profile}.tsx',
            // The widget registry loads D3 during the config control test.
            'frontend/chimera/src/components/widgets/subscription-quota-wave.tsx',
            'frontend/ui/src/index.ts',
            'frontend/chimera/src/**/*.worker.ts',
          ],
          include: [
            'react',
            'react-dom',
            'react-dom/client',
            'react/jsx-runtime',
            'react/jsx-dev-runtime',
            '@tanstack/react-query',
            '@tanstack/react-router',
            '@tauri-apps/api/core',
            '@tauri-apps/api/event',
            '@tauri-apps/api/webviewWindow',
            'clsx',
            'filesize',
            'monaco-editor',
            'nanoid',
            'react-use/esm/factory/createBreakpoint',
            'react-use/esm/useUpdateEffect',
            'tailwind-merge',
            'vitest-browser-react',
          ],
        },
        test: {
          name: 'browser',
          include: browserTests,
          browser: {
            enabled: true,
            headless: true,
            provider: playwright(),
            instances: [{ browser: 'chromium' }],
          },
        },
      },
    ],
  },
});

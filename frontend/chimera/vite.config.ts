import path from 'node:path';
import { paraglideVitePlugin } from '@inlang/paraglide-js';
import tailwindPlugin from '@tailwindcss/vite';
import { tanstackRouter } from '@tanstack/router-plugin/vite';
import legacy from '@vitejs/plugin-legacy';
import react from '@vitejs/plugin-react';
import { NodePackageImporter } from 'sass-embedded';
import AutoImport from 'unplugin-auto-import/vite';
import IconsResolver from 'unplugin-icons/resolver';
import Icons from 'unplugin-icons/vite';
import { defineConfig, UserConfig } from 'vite';
import { createHtmlPlugin } from 'vite-plugin-html';
import sassDts from 'vite-plugin-sass-dts';
import svgr from 'vite-plugin-svgr';

const IS_NIGHTLY = process.env.NIGHTLY?.toLowerCase() === 'true';

// https://vitejs.dev/config/
export default defineConfig(({ command, mode, isPreview }) => {
  const isDev = command === 'serve';
  // Don't block Linux WebKit startup on an external debugging script.
  const enableReactScan =
    isDev &&
    !isPreview &&
    mode === 'development' &&
    (process.platform !== 'linux' || process.env.CHIMERA_REACT_SCAN === '1');

  const config = {
    // root: "/",
    clearScreen: false,
    server: {
      port: 3000,
      // Revalidate optimized modules when the desktop WebView outlives Vite.
      headers: isDev && !isPreview ? { 'Cache-Control': 'no-cache' } : {},
    },
    css: {
      preprocessorOptions: {
        scss: {
          importers: [new NodePackageImporter()],
        },
      },
    },
    plugins: [
      tailwindPlugin(),
      legacy({
        renderLegacyChunks: false,
        modernTargets: ['edge>=109', 'safari>=15'],
        modernPolyfills: true,
        additionalModernPolyfills: [
          'core-js/modules/es.object.has-own.js',
          'core-js/modules/web.structured-clone.js',
          'core-js/modules/es.array.at.js',
        ],
      }),
      createHtmlPlugin({
        inject: {
          data: {
            title: 'Clash Chimera',
            injectScript: enableReactScan
              ? '<script src="https://unpkg.com/react-scan/dist/auto.global.js"></script>'
              : '',
          },
        },
      }),
      tanstackRouter({
        target: 'react',
        autoCodeSplitting: true,
        routesDirectory: `src/pages`,
        generatedRouteTree: `src/routeTree.gen.ts`,
        routeFileIgnorePattern: '_modules',
      }),
      svgr({
        svgrOptions: { jsxRuntime: 'automatic', prettier: false },
        oxcOptions: {
          jsx: { runtime: 'automatic' },
        },
      }),
      react(),
      AutoImport({
        resolvers: [
          IconsResolver({
            prefix: 'Icon',
            extension: 'jsx',
          }),
        ],
      }),
      Icons({
        compiler: 'jsx', // or 'solid'
      }),
      sassDts({ esmExport: true, legacyFileFormat: true }),
      paraglideVitePlugin({
        project: './project.inlang',
        outdir: './src/paraglide',
        // `custom-extension` reports the locale cached from a previous run and
        // returns undefined on a first launch, so `baseLocale` has to terminate
        // the chain. `LanguageProvider` then applies the system-derived
        // language the backend resolved.
        strategy: ['custom-extension', 'baseLocale'],
      }),
    ],
    resolve: {
      alias: [
        { find: '@root', replacement: path.resolve('../../') },
        { find: '@repo', replacement: path.resolve('../../') },
        { find: '@', replacement: path.resolve('./src') },
        { find: '~', replacement: path.resolve('.') },
        { find: '@chimera/utils', replacement: path.resolve('../utils/src') },
        { find: '@interface', replacement: path.resolve('../interface/src') },
        {
          // monaco-worker-manager (monaco-yaml dep) still imports the pre-0.56
          // deep `monaco-editor/esm/vs/*` paths; rewrite them to specifiers the
          // new exports map resolves to the same files.
          find: /^monaco-editor\/esm\/vs\//,
          replacement: 'monaco-editor/',
        },
      ],
      dedupe: ['react', 'react-dom', '@tanstack/react-query'],
    },
    optimizeDeps: {
      entries: ['./src/main.tsx'],
      // Prebundle shared MUI chunks before lazy legacy routes are requested.
      include: [
        '@tauri-apps/api',
        'clsx',
        'react',
        'react-dom',
        '@mui/material',
        '@mui/material/styles',
        '@mui/material/Switch',
        '@mui/material/IconButton',
        '@mui/material/ListItemText',
      ],
    },
    // esbuild: {
    //   drop: isDev ? undefined : ['debugger'],
    //   pure: isDev || IS_NIGHTLY ? [] : ['console.log'],
    // },
    worker: {
      format: 'es',
      rolldownOptions: {
        output: {
          manualChunks: (id) => {
            if (id.includes('monaco-editor/esm/vs/language/css/css.worker')) {
              return 'css-worker';
            }

            if (id.includes('monaco-editor/esm/vs/language/json/json.worker')) {
              return 'json-worker';
            }

            if (
              id.includes('monaco-editor/esm/vs/language/typescript/ts.worker')
            ) {
              return 'ts-worker';
            }

            if (id.includes('monaco-editor/esm/vs/editor/editor.worker')) {
              return 'editor-worker';
            }

            if (id.includes('monaco-yaml/yaml.worker')) {
              return 'yaml-worker';
            }
          },
        },
      },
    },
    build: {
      outDir: '../../backend/tauri/tmp/dist',
      emptyOutDir: true,
      sourcemap: isDev || IS_NIGHTLY ? 'inline' : false,
    },
    define: {
      // A shared CI artifact is consumed by all three host platforms.
      OS_PLATFORM:
        process.env.CHIMERA_CI_SHARED_FRONTEND === '1'
          ? 'undefined'
          : JSON.stringify(process.platform),
      WIN_PORTABLE: !!process.env.VITE_WIN_PORTABLE,
      IS_NIGHTLY: IS_NIGHTLY,
    },
    html: {},
  } satisfies UserConfig;
  return config;
});

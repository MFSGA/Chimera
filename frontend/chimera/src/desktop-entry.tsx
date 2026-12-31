import { createRouter, RouterProvider } from '@tanstack/react-router';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import React from 'react';
import { createRoot } from 'react-dom/client';
import { windowBoot } from '@/utils/window-boot';
import { routeTree } from './routeTree.gen';
import { reactRootErrorOptions } from './services/error-reporting';

// Set up a Router instance
const router = createRouter({
  routeTree,
  defaultPreload: 'intent',
});

// Register things for typesafety
declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router;
  }
}

export function mountDesktop() {
  const currentWindow = getCurrentWebviewWindow();

  if (currentWindow.label === 'main') {
    const root = document.documentElement;
    const prefersDark = window.matchMedia(
      '(prefers-color-scheme: dark)',
    ).matches;

    const mode = windowBoot.state?.settings.theme_mode;
    const dark = mode && mode !== 'system' ? mode === 'dark' : prefersDark;
    root.classList.add('chimera-main');
    root.classList.toggle('dark', dark);
    root.classList.toggle('light', !dark);
  }

  const container = document.getElementById('root')!;

  createRoot(container, reactRootErrorOptions).render(
    <React.StrictMode>
      <RouterProvider router={router} />
    </React.StrictMode>,
  );
}

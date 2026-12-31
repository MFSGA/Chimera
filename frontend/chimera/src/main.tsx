import './assets/styles/fonts.css';
import './assets/styles/tailwind.css';
import './assets/styles/main.css';
import { isTauri } from '@interface/ipc/connection-details-channel';
// Register the locale strategy before either application renders.
import '@/utils/language';
import { applyWindowBoot } from '@/services/window-boot';
import { windowBoot } from '@/utils/window-boot';

// Keep native routes in the desktop entry. Browser error reporting waits for RPC discovery.
if (isTauri()) {
  applyWindowBoot(windowBoot);
  void import('./desktop-entry').then(({ mountDesktop }) => mountDesktop());
} else {
  const root = document.documentElement;
  const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
  root.classList.add('chimera-main');
  root.classList.toggle('dark', prefersDark);
  root.classList.toggle('light', !prefersDark);
  void import('./browser-entry').then(({ mountBrowser }) => mountBrowser());
}

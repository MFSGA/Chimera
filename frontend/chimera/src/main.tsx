import './assets/styles/fonts.css';
import './assets/styles/tailwind.css';
import './assets/styles/main.css';
import { isTauri } from '@interface/ipc/connection-details-channel';
// Register the locale strategy before either application renders.
import '@/utils/language';

// Do not evaluate the native route graph or its error reporter in a browser.
if (isTauri()) {
  void import('./desktop-entry').then(({ mountDesktop }) => mountDesktop());
} else {
  const root = document.documentElement;
  const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
  root.classList.add('chimera-main');
  root.classList.toggle('dark', prefersDark);
  root.classList.toggle('light', !prefersDark);
  void import('./browser-entry').then(({ mountBrowser }) => mountBrowser());
}

import { isTauri } from '../connection-details-channel';

export type Bridge = 'tauri' | 'none';
export type Surface = 'desktop' | 'browser' | 'unavailable';
export interface RuntimeInfo {
  bridge: Bridge;
  platform: { surface: Surface };
}

/** Native ownership is detected by Tauri, not a user-agent or URL heuristic. */
export function detectRuntime(): RuntimeInfo {
  if (isTauri()) return { bridge: 'tauri', platform: { surface: 'desktop' } };
  return {
    bridge: 'none',
    platform: {
      surface: typeof window === 'undefined' ? 'unavailable' : 'browser',
    },
  };
}

export interface BrowserAdapter {
  alert: (message: string) => void;
  confirm: (message: string) => boolean;
  navigate: (url: string) => void;
  openExternal: (url: string) => void;
  download: (url: string) => void;
}

export function createBrowserAdapter(
  surface: Surface = detectRuntime().platform.surface,
): BrowserAdapter | null {
  if (surface !== 'browser' || typeof window === 'undefined') return null;
  return {
    alert: (message) => window.alert(message),
    confirm: (message) => window.confirm(message),
    navigate: (url) => window.location.assign(url),
    openExternal: (url) => window.open(url, '_blank', 'noopener,noreferrer'),
    download: (url) => {
      const anchor = window.document.createElement('a');
      anchor.href = url;
      anchor.click();
    },
  };
}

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

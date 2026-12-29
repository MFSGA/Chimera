import {
  mutations,
  queries,
  useTrayIcon,
  type TrayIcon,
} from '@chimera/interface';
import type { LazyImageProps } from '@chimera/ui/lazy-image';
import { createContext, useContext, type ComponentType } from 'react';
import { TrayImage } from '@/components/ui/image';
import { m } from '@/paraglide/messages';
import {
  ICON_SET_MODES,
  TRAY_ICON_PRESETS,
  type IconSetPreset,
  type TrayIconStateMode,
} from './icon-set-presets';

/**
 * Where an icon set with an icon per proxy state is stored: the tray's, or the
 * statistic widget's own. The icon set editor reads and writes through it, so
 * one editor serves both.
 */
export interface IconSetStore {
  useIcon: (mode: TrayIcon, version?: number) => string | undefined;
  Image: ComponentType<
    Omit<LazyImageProps, 'src'> & { mode: TrayIcon; version?: number }
  >;
  isSetQuery: typeof queries.isTrayIconSet;
  setIcon: typeof mutations.setTrayIcon;
  setIconFromBytes: typeof mutations.setTrayIconFromBytes;
  /** Identifies the icon set in preset detection. */
  kind: 'tray' | 'widget';
  isSetKey: string;
  /** The states the set has an icon for. */
  modes: TrayIconStateMode[];
  presets: IconSetPreset[];
  messages: {
    label: () => string;
    presetTitle: () => string;
    setSuccess: () => string;
    setFailed: () => string;
  };
}

export const TRAY_ICON_STORE: IconSetStore = {
  useIcon: useTrayIcon,
  Image: TrayImage,
  isSetQuery: (mode) => queries.isTrayIconSet(mode),
  setIcon: mutations.setTrayIcon,
  setIconFromBytes: mutations.setTrayIconFromBytes,
  kind: 'tray',
  isSetKey: 'isTrayIconSet',
  modes: ICON_SET_MODES,
  presets: TRAY_ICON_PRESETS,
  messages: {
    label: m.settings_chimera_tray_icon,
    presetTitle: m.settings_chimera_tray_icon_preset_title,
    setSuccess: m.settings_chimera_tray_icon_set_success,
    setFailed: m.settings_chimera_tray_icon_set_failed,
  },
};

const IconSetStoreContext = createContext<IconSetStore>(TRAY_ICON_STORE);

export const IconSetStoreProvider = IconSetStoreContext.Provider;

export const useIconSetStore = () => useContext(IconSetStoreContext);

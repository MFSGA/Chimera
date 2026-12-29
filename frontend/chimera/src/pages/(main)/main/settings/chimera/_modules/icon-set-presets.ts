import type { TrayNormalIconTone } from '@chimera/interface';
import chimeraIcon from '@root/backend/tauri/icons/32x32.png';
import { m } from '@/paraglide/messages';

export type TrayIconStateMode =
  'normal' | 'tun' | 'system_proxy' | 'transparent_proxy';

/** The states every icon set has; Linux trays add the transparent proxy. */
export const ICON_SET_MODES: TrayIconStateMode[] = [
  'normal',
  'tun',
  'system_proxy',
];

/** The bar an icon preview sits on, for the logos that suit one bar color. */
export type IconPreviewBar = 'dark' | 'light';

export interface IconPreview {
  src: string;
  filter?: string;
  bar?: IconPreviewBar;
  /** The plate's second look, for art that has a variant per bar. */
  alt?: { src: string; bar: IconPreviewBar; filter?: string };
}

interface PresetBase {
  id: string;
  label: () => string;
  hint?: () => string;
  /** The bars the artwork is made for; both when omitted. */
  bars?: IconPreviewBar[];
  /** One per state, in the order of `ICON_SET_MODES`. */
  previews: IconPreview[];
}

/**
 * A preset that removes the stored icons so the bundled logos show, with the
 * normal logo in `tone`.
 */
export interface TonePreset extends PresetBase {
  kind: 'tone';
  tone: TrayNormalIconTone;
}

/** A preset that uploads its artwork into every state. */
export interface UploadPreset extends PresetBase {
  kind: 'upload';
  icons: Record<TrayIconStateMode, string>;
}

export type IconSetPreset = TonePreset | UploadPreset;

const CHIMERA_ICONS: Record<TrayIconStateMode, string> = {
  normal: chimeraIcon,
  tun: chimeraIcon,
  system_proxy: chimeraIcon,
  transparent_proxy: chimeraIcon,
};

// Match the native tray's alpha-only rendering without changing the shared artwork.
const whiteLogo = {
  src: chimeraIcon,
  bar: 'dark' as const,
  filter: 'brightness(0) invert(1)',
};
const blackLogo = {
  src: chimeraIcon,
  bar: 'light' as const,
  filter: 'brightness(0)',
};

const CHIMERA_PRESET: UploadPreset = {
  kind: 'upload',
  id: 'chimera',
  label: m.settings_chimera_tray_icon_preset_chimera,
  previews: ICON_SET_MODES.map((mode) => ({
    src: CHIMERA_ICONS[mode],
    bar: 'dark',
  })),
  icons: CHIMERA_ICONS,
};

const proxyPreviews = (bar: IconPreviewBar): IconPreview[] => [
  { src: CHIMERA_ICONS.tun, bar },
  { src: CHIMERA_ICONS.system_proxy, bar },
];

export const TRAY_ICON_PRESETS: IconSetPreset[] = [
  {
    kind: 'tone',
    id: 'chimera_auto',
    tone: 'auto',
    label: m.settings_chimera_tray_icon_preset_chimera_auto,
    hint: m.settings_chimera_tray_icon_preset_chimera_auto_hint,
    previews: [{ ...whiteLogo, alt: blackLogo }, ...proxyPreviews('dark')],
  },
  {
    kind: 'tone',
    id: 'chimera_white',
    tone: 'white',
    label: m.settings_chimera_tray_icon_preset_chimera_white,
    hint: m.settings_chimera_tray_icon_preset_chimera_white_hint,
    bars: ['dark'],
    previews: [whiteLogo, ...proxyPreviews('dark')],
  },
  {
    kind: 'tone',
    id: 'chimera_black',
    tone: 'black',
    label: m.settings_chimera_tray_icon_preset_chimera_black,
    hint: m.settings_chimera_tray_icon_preset_chimera_black_hint,
    bars: ['light'],
    previews: [blackLogo, ...proxyPreviews('light')],
  },
  CHIMERA_PRESET,
];

export const WIDGET_ICON_PRESETS: IconSetPreset[] = [CHIMERA_PRESET];

export type IconLibraryGroup = 'chimera';

export interface IconLibraryItem {
  id: string;
  src: string;
  bar: IconPreviewBar;
  group: IconLibraryGroup;
  family: () => string;
  mode: TrayIconStateMode;
}

/** The order and headings of the library's groups. */
export const ICON_LIBRARY_GROUPS: {
  id: IconLibraryGroup;
  title: () => string;
}[] = [{ id: 'chimera', title: m.settings_chimera_tray_icon_preset_chimera }];

/** The bundled artwork a custom set can take, for the states in `modes`. */
export const iconLibrary = (modes: TrayIconStateMode[]): IconLibraryItem[] => [
  ...modes.map((mode) => ({
    id: `chimera-${mode}`,
    src: CHIMERA_ICONS[mode],
    bar: 'dark' as const,
    group: 'chimera' as const,
    family: m.settings_chimera_tray_icon_preset_chimera,
    mode,
  })),
];

/** The plate a preset's artwork sits on for one state. */
export const presetStateIcon = (
  preset: IconSetPreset,
  mode: TrayIconStateMode,
): IconPreview => {
  const bar = preset.bars?.length === 1 ? preset.bars[0] : 'dark';

  if (preset.kind === 'upload') {
    return { src: preset.icons[mode], bar };
  }

  if (mode !== 'normal') {
    return { src: CHIMERA_ICONS[mode], bar };
  }

  if (preset.tone === 'black') {
    return blackLogo;
  }

  return preset.tone === 'white' ? whiteLogo : preset.previews[0];
};

/** The artwork a preset shows on one bar, for the preview of that bar. */
export const presetBarIcon = (
  preset: IconSetPreset,
  mode: TrayIconStateMode,
  bar: IconPreviewBar,
) => {
  const icon = presetStateIcon(preset, mode);

  return icon.alt?.bar === bar ? icon.alt : icon;
};

export const stateLabels = (): Record<TrayIconStateMode, string> => ({
  normal: m.settings_chimera_tray_icon_normal(),
  tun: m.settings_chimera_tray_icon_tun(),
  system_proxy: m.settings_chimera_tray_icon_system_proxy(),
  transparent_proxy: m.settings_chimera_tray_icon_transparent_proxy(),
});

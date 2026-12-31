import type {
  AgentSkillInstallation,
  ClashCore_Deserialize,
  CliInstallation,
  CliIntegration,
  CopyEnvOption,
  EditorWindowType,
  FileDialogFilter,
  NativeDialogButtons,
  NativeDialogKind,
  ProfileFileOpener,
  ProfileId,
  SkillAgent,
  TrayIcon,
} from '../bindings';
import type { SharedUnitMutationOutcome } from './client';
import { createCommandTransport } from './command-transport';
import { detectRuntime } from './runtime';

// Native commands must never send clipboard data, paths or dialog text to
// the browser HTTP transport, even if called outside the UI adapters.
async function invoke<T>(method: string, params?: Record<string, unknown>) {
  const runtime = detectRuntime();
  if (runtime.bridge !== 'tauri') {
    throw new Error('Native commands require the desktop bridge');
  }
  return createCommandTransport(
    runtime.bridge,
    runtime.platform.surface,
  ).invoke<T>(method, params);
}

export const nativeCommands = {
  setTrayIcon: (mode: TrayIcon, path: string | null) =>
    invoke<null>('set_tray_icon', { mode, path }),
  setWidgetIcon: (mode: TrayIcon, path: string | null) =>
    invoke<null>('set_widget_icon', { mode, path }),
  getCoreVersion: (coreType: ClashCore_Deserialize) =>
    invoke<string>('get_core_version', { coreType }),
  getCliIntegration: () => invoke<CliIntegration>('get_cli_integration'),
  installCli: () => invoke<CliInstallation>('install_cli'),
  setCliUserPath: (enabled: boolean) =>
    invoke<null>('set_cli_user_path', { enabled }),
  installAgentSkill: (agent: SkillAgent, force: boolean) =>
    invoke<AgentSkillInstallation>('install_agent_skill', { agent, force }),
  collectLogs: () => invoke<null>('collect_logs'),
  copyClashEnv: (envType: CopyEnvOption) =>
    invoke<void>('copy_clash_env', { envType }),
  openAppConfigDir: () => invoke<null>('open_app_config_dir'),
  openAppDataDir: () => invoke<null>('open_app_data_dir'),
  openCoreDir: () => invoke<null>('open_core_dir'),
  openLogsDir: () => invoke<null>('open_logs_dir'),
  openWebUrl: (url: string) => invoke<null>('open_web_url', { url }),
  openThat: (path: string) => invoke<null>('open_that', { path }),
  viewProfile: (uid: ProfileId) => invoke<null>('view_profile', { uid }),
  openProfile: (uid: ProfileId) => invoke<null>('open_profile', { uid }),
  setProfileFileOpener: (opener: ProfileFileOpener) =>
    invoke<SharedUnitMutationOutcome>('set_profile_file_opener', { opener }),
  saveWindowSizeState: (label: string) =>
    invoke<null>('save_window_size_state', { label }),
  acceptUsageNotice: ({
    revision,
    language,
  }: {
    revision: import('../bindings').NoticeRevision;
    language: import('../bindings').I18nLanguage_Serialize;
  }) =>
    invoke<SharedUnitMutationOutcome>('accept_usage_notice', {
      revision,
      language,
    }),
  openCandidateConfigWindow: (snapshotId: string) =>
    invoke<null>('open_candidate_config_window', { snapshotId }),
  getDetachedSections: () =>
    invoke<import('../bindings').NavigationSection[]>('get_detached_sections'),
  openSectionWindow: (
    section: import('../bindings').NavigationSection,
    path: string | null,
  ) => invoke<null>('open_section_window', { section, path }),
  openSectionInMainWindow: (path: string) =>
    invoke<null>('open_section_in_main_window', { path }),
  createMainWindow: () => invoke<null>('create_main_window'),
  createDebugTrayMenuWindow: () =>
    invoke<null>('create_debug_tray_menu_window'),
  createEditorWindow: (windowType: EditorWindowType, uid: string | null) =>
    invoke<null>('create_editor_window', { windowType, uid }),
  createLegacyWindow: () => invoke<null>('create_legacy_window'),
  reportWindowReady: () => invoke<null>('report_window_ready'),
  restartApplication: () => invoke<null>('restart_application'),
  quitApplication: () => invoke<void>('quit_application'),
  readClipboardText: () => invoke<string>('read_clipboard_text'),
  writeClipboardText: (text: string) =>
    invoke<null>('write_clipboard_text', { text }),
  showNativeNotification: (title: string, body: string | null) =>
    invoke<null>('show_native_notification', { title, body }),
  showNativeMessageDialog: (
    message: string,
    title: string | null,
    kind: NativeDialogKind,
    buttons: NativeDialogButtons,
  ) =>
    invoke<string>('show_native_message_dialog', {
      message,
      title,
      kind,
      buttons,
    }),
  askNativeDialog: (
    message: string,
    title: string | null,
    kind: NativeDialogKind,
  ) => invoke<boolean>('ask_native_dialog', { message, title, kind }),
  openNativeFileDialog: (title: string | null, filters: FileDialogFilter[]) =>
    invoke<string | null>('open_native_file_dialog', { title, filters }),
  /**  Asks the user to pick a folder; `None` when the dialog was dismissed. */
  openNativeFolderDialog: (title: string | null) =>
    invoke<string | null>('open_native_folder_dialog', { title }),
};

import { unwrapResult } from '../utils';
import { commands } from './bindings';
import { nativeCommands } from './rpc-transport/native';

export { isTauri } from './connection-details-channel';
export * from './system-dns';
export * from './profile-folders';
export * from './proxy-group-layout';
export * from './native-proxy-delay';
export * from './use-profile';
export * from './use-profile-sync';
export * from './use-local-ip-probe';
export * from './use-public-ip-sources';
export * from './use-runtime-transform-diagnostics';
export * from './consts';

export { commands, events } from './bindings';
export { mutations, queries } from './query-bindings';
export {
  MutationUnconfirmedError,
  invokeMutation,
  invokeQuery,
  unwrapQueryOptions,
} from './query-options';
export type * from './bindings';
/** @deprecated Use ClashApiConfig for the running controller's config. */
export type { ClashApiConfig as ClashConfig } from './bindings';
/** @deprecated The extended runtime projection is backend-internal. */
export type { ClashApiConfig as ClashRuntimeConfig } from './bindings';
export * from './use-settings';
export * from './settings-conversions';
export * from './use-clash-config';
export * from './use-clash-core-config';
export * from './use-clash-connections';
export * from './use-clash-rules';
export * from './use-clash-proxies-provider';
export * from './use-clash-rules-provider';
/** 7 */
export * from './use-proxy-mode';
/** 8 */
export * from './use-clash-proxies';
export * from './use-native-proxies';
export * from './use-proxy-group-icons';
export * from './use-native-proxy-actions';
/** 9 */
export * from './core-version';
export * from './use-clash-cores';
export * from './use-config-features';
/** 10 */
export * from './use-clash-version';
export * from './use-clash-info';
export * from './use-clash-logs';
export * from './use-core-logs';
export * from './use-clash-memory';
export * from './use-clash-traffic';
export * from './use-traffic';
/** 11 */
export * from './use-profile-content';
/** 12 */
export * from './use-runtime-profile';

export * from './use-system-service';
export * from './use-system-proxy';
export * from './use-platform';
export {
  useCliIntegration,
  useSetCliUserPath,
  useInstallAgentSkill,
} from './use-cli-integration';
export * from './use-core-agent-skills';
export * from './use-server-port';
export * from './icon-transport';
export * from './use-icon';
export * from './use-core-dir';
export * from './use-service-prompt';

// manually added
export const openUWPTool = commands.invokeUwpTool;
export const openAppConfigDir = nativeCommands.openAppConfigDir;
export const openAppDataDir = nativeCommands.openAppDataDir;
export const openCoreDir = nativeCommands.openCoreDir;
export const openLogsDir = nativeCommands.openLogsDir;
export const collectLogs = nativeCommands.collectLogs;
export const getCustomAppDir = commands.getCustomAppDir;
export const setCustomAppDir = commands.setCustomAppDir;
export async function migrateConfigDir(title: string) {
  const selected = await nativeCommands.openNativeFolderDialog(title);
  if (selected) unwrapResult(await setCustomAppDir(selected));
}

export * from './use-file-logs';

export * from './configuration-status';

export * from './use-remote-access';

export * from './rpc-transport';

export { createQueryBindings } from './rpc-query-bindings';

export * from './use-rpc-observations';

export * from './use-rpc-settings';

export * from './use-rpc-file-logs';

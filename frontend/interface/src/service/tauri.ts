import {
  commands,
  type IpsbResponse,
  type UpdaterSummary,
} from '../ipc/bindings';
import { restartCoreSidecar } from '../ipc/core-mutation';
import { createCommandTransport } from '../ipc/rpc-transport/command-transport';
import { nativeCommands } from '../ipc/rpc-transport/native';
import { unwrapResult } from '../utils';

export type IPSBResponse = IpsbResponse;

export const isAppImage = async () => {
  return unwrapResult(await commands.isAppimage());
};

export const openThat = async (path: string) => {
  await nativeCommands.openThat(path);
};

export const collectEnvs = async (): Promise<string> => {
  return unwrapResult(await commands.collectEnvs());
};

export const cleanupProcesses = async () => {
  unwrapResult(await commands.cleanupProcesses());
};

export const getServerPort = async () => {
  return unwrapResult(await commands.getServerPort());
};

export const inspectUpdater = async (
  updaterId: number,
): Promise<UpdaterSummary> => {
  return createCommandTransport().invoke<UpdaterSummary>('inspect_updater', {
    updaterId,
  });
};

export const getStorageItem = async (key: string) => {
  const item = unwrapResult(await commands.getStorageItem(key));
  return item.value;
};

export const setStorageItem = async (key: string, value: string) => {
  unwrapResult(await commands.setStorageItem(key, value, null));
};

export const removeStorageItem = async (key: string) => {
  unwrapResult(await commands.removeStorageItem(key));
};

export const restartSidecar = async () => {
  await restartCoreSidecar(commands);
};

export const isPortable = async () => {
  return unwrapResult(await commands.isPortable());
};

export const getCoreStatus = async () => {
  return unwrapResult(await commands.getCoreStatus());
};

export const urlDelayTest = async (url: string, expectedStatus: number) => {
  return unwrapResult(await commands.urlDelayTest(url, expectedStatus));
};

export const getIpsbASN = async (): Promise<IpsbResponse> => {
  return unwrapResult(await commands.getIpsbAsn());
};

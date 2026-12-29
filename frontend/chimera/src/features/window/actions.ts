import { nativeCommands as rpc } from '@chimera/interface';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

const currentWindow = getCurrentWebviewWindow();

export const saveCurrentWindowState = async () => {
  try {
    await rpc.saveWindowSizeState(currentWindow.label);
  } catch (error) {
    console.error('Failed to save window state before close', error);
  }

  return true;
};

export const closeCurrentWindow = async () => {
  await saveCurrentWindowState();
  await currentWindow.close();
};

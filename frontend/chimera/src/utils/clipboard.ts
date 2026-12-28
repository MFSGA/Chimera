import { isTauri } from '@interface/ipc/connection-details-channel';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';

/**
 * Copies through a hidden `<textarea>` where `navigator.clipboard` is missing:
 * a WebUI page served over plain HTTP is not a secure context.
 */
function copyWithSelection(text: string) {
  const field = document.createElement('textarea');
  field.value = text;
  field.setAttribute('readonly', '');
  field.style.position = 'fixed';
  field.style.opacity = '0';
  document.body.appendChild(field);
  try {
    field.select();
    if (!document.execCommand('copy')) {
      throw new Error('Copying to the clipboard was refused');
    }
  } finally {
    field.remove();
  }
}

export const writeClipboardText = async (text: string) => {
  if (isTauri()) return await writeText(text);
  if (navigator.clipboard) return navigator.clipboard.writeText(text);
  return copyWithSelection(text);
};

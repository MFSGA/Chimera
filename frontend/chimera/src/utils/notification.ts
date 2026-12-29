import {
  nativeCommands as commands,
  createBrowserAdapter,
  detectRuntime,
  isPortable,
  type NativeDialogButtons,
  type NativeDialogKind,
} from '@chimera/interface';
import type { MessageDialogOptions } from '@tauri-apps/plugin-dialog';
import {
  isPermissionGranted,
  requestPermission,
} from '@tauri-apps/plugin-notification';
import { Notice } from '@/components/base';

let permissionGranted: boolean | null = null;
let portable: boolean | null = null;

const checkPermission = async () => {
  if (permissionGranted == null) {
    permissionGranted = await isPermissionGranted();
  }
  if (!permissionGranted) {
    const permission = await requestPermission();
    permissionGranted = permission === 'granted';
  }
  return permissionGranted;
};

export type NotificationOptions = {
  title: string;
  body?: string;
  type?: NotificationType;
};

export enum NotificationType {
  Success = 'success',
  Info = 'info',
  // Warn = "warn",
  Error = 'error',
}

export const notification = async ({
  title,
  body,
  type = NotificationType.Info,
}: NotificationOptions) => {
  if (!title) {
    throw new Error('missing message argument!');
  }
  if (detectRuntime().platform.surface === 'browser') {
    Notice[type](body ? title + ': ' + body : title);
    return;
  }
  if (portable === null) {
    portable = await isPortable();
  }
  const permissionGranted = portable || (await checkPermission());
  if (portable || !permissionGranted) {
    // fallback to mui notification
    Notice[type](`${title} ${body ? `: ${body}` : ''}`);
    // throw new Error("notification permission not granted!");
    return;
  }
  await commands.showNativeNotification(title, body || null);
};

type MessageOptions = {
  title?: string;
  kind?: NativeDialogKind;
};

export const ask = async (
  value: string,
  options?: string | Pick<MessageOptions, 'title' | 'kind'>,
) => {
  const runtime = detectRuntime();
  if (runtime.platform.surface === 'browser') {
    return createBrowserAdapter()?.confirm(value) ?? false;
  }
  if (runtime.bridge !== 'tauri') {
    throw new Error('Dialogs are unavailable in this runtime');
  }

  const title =
    typeof options === 'string' ? options : (options?.title ?? null);
  const kind = typeof options === 'string' ? 'info' : (options?.kind ?? 'info');
  return await commands.askNativeDialog(value, title, kind);
};

// Legacy dialogs still support custom labels and wait for dismissal.
function dialogButtons(options?: MessageDialogOptions): NativeDialogButtons {
  const buttons = options?.buttons;
  if (!buttons && options?.okLabel) {
    return { type: 'ok_custom', ok: options.okLabel };
  }
  switch (buttons) {
    case undefined:
    case 'Ok':
      return { type: 'ok' };
    case 'OkCancel':
      return { type: 'ok_cancel' };
    case 'YesNo':
      return { type: 'yes_no' };
    case 'YesNoCancel':
      return { type: 'yes_no_cancel' };
    default:
      if ('yes' in buttons && buttons.yes !== undefined) {
        return {
          type: 'yes_no_cancel_custom',
          yes: buttons.yes,
          no: buttons.no,
          cancel: buttons.cancel,
        };
      }
      if ('cancel' in buttons && buttons.cancel !== undefined) {
        return {
          type: 'ok_cancel_custom',
          ok: buttons.ok,
          cancel: buttons.cancel,
        };
      }
      return { type: 'ok_custom', ok: buttons.ok };
  }
}

export const message = async (
  value: string,
  options?: string | MessageDialogOptions,
) => {
  const runtime = detectRuntime();
  if (runtime.platform.surface === 'browser') {
    createBrowserAdapter()?.alert(value);
    return;
  }
  if (runtime.bridge !== 'tauri') {
    throw new Error('Dialogs are unavailable in this runtime');
  }
  const dialog = typeof options === 'object' ? options : undefined;
  const title = dialog
    ? dialog.title
      ? `Clash Chimera - ${dialog.title}`
      : 'Clash Chimera'
    : typeof options === 'string'
      ? options
      : null;
  await commands.showNativeMessageDialog(
    value,
    title,
    dialog?.kind ?? 'info',
    dialogButtons(dialog),
  );
};

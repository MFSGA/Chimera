import { isPortable } from '@chimera/interface';
import {
  MessageDialogOptions,
  message as tauriMessage,
} from '@tauri-apps/plugin-dialog';
import {
  isPermissionGranted,
  Options,
  requestPermission,
  sendNotification,
} from '@tauri-apps/plugin-notification';
import { Notice } from '@/components/base';
import { requestFeedback } from '@/components/providers/feedback-provider';
import { formatError } from './index';
import { candidateSnapshotId } from './ipc-error';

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
  const options: Options = {
    title,
  };
  if (body) options.body = body;
  sendNotification(options);
};

export type MessageOptions = MessageDialogOptions & {
  /** Only a typed desktop failure can add a link to an unpublished candidate. */
  error?: unknown;
  candidate?: string;
  modal?: boolean;
};

export const message = async (
  value: string,
  options?: string | MessageOptions | undefined,
) => {
  if (typeof options === 'object') {
    const {
      error,
      candidate = candidateSnapshotId(error),
      modal,
      ...dialog
    } = options;
    if (
      candidate &&
      requestFeedback({
        message: value.replace(/https?:\/\/[^\s]+/gi, '[…]'),
        modal,
        kind: dialog.kind === 'warning' ? 'warning' : 'error',
        details: error
          ? formatError(error).replace(/https?:\/\/[^\s]+/gi, '[…]')
          : undefined,
        candidate,
      })
    ) {
      return;
    }
    await tauriMessage(value, {
      ...dialog,
      title: options.title
        ? `Clash Chimera - ${options.title}`
        : 'Clash Chimera',
    });
  } else {
    await tauriMessage(value, options);
  }
};

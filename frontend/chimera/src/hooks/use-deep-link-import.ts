import {
  commands,
  events,
  unwrapResult,
  useProfile,
  type PendingDeepLinkEntry,
} from '@chimera/interface';
import { useNavigate } from '@tanstack/react-router';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useEffect, useRef } from 'react';
import { Notice } from '@/components/base';
import { useImportUrl } from '@/components/profile-import/import-url-provider';
import { parseDeepLink } from '@/features/deep-link/parser';
import {
  applySettingsDeepLink,
  type DeepLinkSettingsGateway,
} from '@/features/deep-link/settings';
import * as m from '@/paraglide/messages';
import { setLocale } from '@/paraglide/runtime';
import { formatError } from '@/utils';
import { receiveDeepLinks } from '@/utils/deep-link';
import { toI18nLanguage } from '@/utils/language';

const APP_WINDOW_LABELS = new Set(['legacy', 'main']);

// Each webview has one listener. Only the backend can grant a claim.
let listenerRegistered = false;

export function useDeepLinkImport() {
  const navigate = useNavigate();
  const importUrl = useImportUrl();
  const importUrlRef = useRef(importUrl);
  importUrlRef.current = importUrl;
  const { create } = useProfile();
  const createRef = useRef(create);
  createRef.current = create;

  useEffect(() => {
    const webview = getCurrentWebviewWindow();
    const windowLabel = webview.label;
    if (listenerRegistered || !APP_WINDOW_LABELS.has(windowLabel)) {
      return;
    }

    listenerRegistered = true;
    let disposed = false;
    let ownsListener = true;

    const releaseListener = () => {
      if (ownsListener) {
        listenerRegistered = false;
        ownsListener = false;
      }
    };

    const settingsGateway: DeepLinkSettingsGateway = {
      getSystemProxyEnabled: async () => {
        const config = unwrapResult(await commands.getAppConfig());
        return config.enable_system_proxy;
      },
      setSystemProxyEnabled: async (enabled) => {
        unwrapResult(
          await commands.patchAppConfig({ enable_system_proxy: enabled }),
        );
      },
      setLanguage: async (locale) => {
        unwrapResult(
          await commands.patchAppConfig({ language: toI18nLanguage(locale) }),
        );
        setLocale(locale);
      },
    };

    const handleDeepLink = async (raw: string) => {
      const command = parseDeepLink(raw);

      switch (command.type) {
        case 'system-proxy':
        case 'language':
          await applySettingsDeepLink(command, settingsGateway);
          return;
        case 'install-config':
          if (windowLabel === 'main') {
            const uid = await importUrlRef.current({
              url: command.url,
              name: command.name ?? null,
              option: null,
            });
            if (uid !== null) {
              Notice.success(m.profile_quick_import_success_message());
            }
            return;
          }
          await createRef.current.mutateAsync({
            type: 'url',
            data: {
              url: command.url,
              name: command.name ?? null,
              option: null,
            },
          });
          Notice.success(m.profile_quick_import_success_message());
          return;
        case 'subscribe-remote-profile': {
          const search = {
            subscribeUrl: command.url,
            subscribeName: command.name,
            subscribeDesc: command.description,
          };
          await navigate(
            windowLabel === 'main'
              ? ({
                  to: '/main/profiles/$type',
                  params: { type: 'profile' },
                  search,
                } as never)
              : ({ to: '/profiles', search } as never),
          );
        }
      }
    };

    const stop = receiveDeepLinks<PendingDeepLinkEntry>(
      {
        listen: (onPoke) =>
          events
            .schemeRequestReceivedEvent(webview)
            .listen(onPoke)
            .catch((error) => {
              releaseListener();
              throw error;
            }),
        take: async () => unwrapResult(await commands.getPendingDeepLinks()),
      },
      async (entry) => {
        // Do not claim the remainder of the batch if this UI went away
        // while the previous import dialog was open.
        if (disposed) return;
        try {
          if (unwrapResult(await commands.claimPendingDeepLink(entry.id))) {
            await handleDeepLink(entry.url);
          }
        } catch (error) {
          Notice.error(
            `Failed to handle deep link: ${formatError(error)}`,
            3000,
          );
        }
      },
      (error) => {
        console.error('[deep-link] delivery failed:', error);
      },
    );

    return () => {
      disposed = true;
      stop();
      releaseListener();
    };
  }, [navigate]);
}

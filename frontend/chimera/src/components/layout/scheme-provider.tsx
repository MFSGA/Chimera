import {
  commands,
  unwrapResult,
  useProfile,
  type PendingDeepLinkEntry,
} from '@chimera/interface';
import { useNavigate } from '@tanstack/react-router';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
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
import { toI18nLanguage } from '@/utils/language';

const APP_WINDOW_LABELS = new Set(['legacy', 'main']);

export const SchemeProvider = () => {
  const navigate = useNavigate();
  const importUrl = useImportUrl();
  const importUrlRef = useRef(importUrl);
  importUrlRef.current = importUrl;
  const { create } = useProfile();
  const createRef = useRef(create);
  createRef.current = create;
  const unlistenRef = useRef<UnlistenFn | null>(null);

  useEffect(() => {
    const windowLabel = getCurrentWebviewWindow().label;
    if (!APP_WINDOW_LABELS.has(windowLabel)) {
      return;
    }

    let disposed = false;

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

    const handleSchemeRequest = async (raw: string) => {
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

    // Events are only wakeups. Drain the durable queue in order so a second
    // deep link cannot replace an open confirmation or lose a claimed request.
    let draining = false;
    let needsDrain = false;
    const drain = async () => {
      needsDrain = true;
      if (draining || disposed) return;
      draining = true;
      try {
        while (needsDrain && !disposed) {
          needsDrain = false;
          const pending = unwrapResult(await commands.getPendingDeepLinks());
          for (const entry of pending) {
            if (disposed) break;
            try {
              if (unwrapResult(await commands.claimPendingDeepLink(entry.id))) {
                await handleSchemeRequest(entry.url);
              }
            } catch (error) {
              console.error(
                '[deep-link] failed to handle pending request',
                error,
              );
              Notice.error(
                `Failed to handle deep link: ${formatError(error)}`,
                3000,
              );
            }
          }
        }
      } finally {
        draining = false;
      }
    };

    const wake = () => {
      void drain().catch((error) =>
        console.error('[deep-link] delivery failed', error),
      );
    };
    const run = async () => {
      const unlisten = await listen<PendingDeepLinkEntry>(
        'scheme-request-received',
        wake,
      );
      if (disposed) {
        unlisten();
        return;
      }
      unlistenRef.current = unlisten;
      await drain();
    };

    run().catch((error) => {
      console.error('[deep-link] initialization failed', error);
    });

    return () => {
      disposed = true;
      unlistenRef.current?.();
      unlistenRef.current = null;
    };
  }, [navigate]);

  return null;
};

export default SchemeProvider;

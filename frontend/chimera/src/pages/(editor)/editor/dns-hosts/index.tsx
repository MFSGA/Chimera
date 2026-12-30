import { useClashSettings } from '@chimera/interface';
import { FloatingBoundaryProvider } from '@chimera/ui/floating-boundary';
import MonacoEditor from '@monaco-editor/react';
import { createFileRoute } from '@tanstack/react-router';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type { editor } from 'monaco-editor';
import { useMemo, useState } from 'react';
import {
  RequireCapability,
  useCapabilities,
} from '@/components/auth/capabilities';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { RestrictedContent } from '@/components/auth/restricted-content';
import { isMacOS, OS } from '@/consts';
import { useDnsEdits, useSavedDns } from '@/hooks/use-dns-settings';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { dnsDraftFromYaml, dnsDraftToYaml } from '@/utils/dns-yaml';
import { ask, message } from '@/utils/notification';
import ActionButton from '../_modules/action-button';
import { EditorFooter } from '../_modules/footer';
import Header from '../_modules/header';
import LoadingSkeleton from '../_modules/loading-skeleton';
import { EDITOR_SHORTCUTS, useShortcuts } from '../_modules/shortcuts';
import { EditorStatus } from '../_modules/status';
import {
  EditorToolbar,
  EditorTools,
  ShortcutTooltip,
} from '../_modules/toolbar';
import { useMonacoTheme } from '../_modules/use-monaco-theme';
import { getMonacoFontFamily } from '../_modules/utils';

export const Route = createFileRoute('/(editor)/editor/dns-hosts/')({
  component: GuardedRouteComponent,
});

function GuardedRouteComponent() {
  return (
    <ProviderCapabilities>
      <RequireCapability
        permission="settings:read"
        fallback={<RestrictedContent />}
      >
        <RouteComponent />
      </RequireCapability>
    </ProviderCapabilities>
  );
}

function RouteComponent() {
  const clientOs = OS;
  const currentWindow = getCurrentWebviewWindow();
  const { isReadOnly } = useCapabilities();
  const readOnly = isReadOnly('settings:write');
  const monacoTheme = useMonacoTheme();

  const [editorInstance, setEditorInstance] =
    useState<editor.IStandaloneCodeEditor | null>(null);
  const [markers, setMarkers] = useState<editor.IMarker[]>([]);
  const [wordWrap, setWordWrap] = useState(true);

  const { saved, query } = useSavedDns();
  const { upsert } = useClashSettings();

  const current = useMemo(
    () => (saved ? dnsDraftToYaml(saved) : null),
    [saved],
  );
  const {
    draft: editorValue,
    setDraft: setEditorValue,
    dirty: isDirty,
    confirmSave,
    markSaved,
  } = useDnsEdits(saved, current);

  const handleSave = useLockFn(async (close?: boolean) => {
    if (readOnly || !saved || editorValue === null) {
      return;
    }

    try {
      if (isDirty) {
        const next = dnsDraftFromYaml(editorValue, saved);
        if (!(await confirmSave())) return;

        await upsert.mutateAsync({ dns: next.dns, hosts: next.hosts });
        markSaved(next);
      }

      if (close) {
        await currentWindow?.close();
      }
    } catch (error) {
      await message(`${m.dns_save_failed()}\n${formatError(error)}`, {
        title: m.common_error(),
        kind: 'error',
      });
    }
  });

  const handleBeforeClose = useLockFn(
    async () =>
      !isDirty ||
      (await ask(m.editor_before_close_message(), { kind: 'warning' })),
  );

  const handleCancel = useLockFn(async () => {
    if (await handleBeforeClose()) {
      await currentWindow?.close();
    }
  });

  useShortcuts(
    [
      [EDITOR_SHORTCUTS.apply, () => handleSave(false)],
      [EDITOR_SHORTCUTS.save, () => handleSave(true)],
      [EDITOR_SHORTCUTS.close, handleCancel],
      [EDITOR_SHORTCUTS.wordWrap, () => setWordWrap((wordWrap) => !wordWrap)],
    ],
    isMacOS,
  );

  const [floatingBoundary, setFloatingBoundary] =
    useState<HTMLDivElement | null>(null);

  return (
    <>
      <Header
        title={m.settings_clash_dns_yaml_title()}
        dirty={isDirty}
        beforeClose={handleBeforeClose}
      />

      <div
        ref={setFloatingBoundary}
        className="relative flex min-h-0 flex-1 flex-col"
        data-slot="app-floating-boundary"
      >
        <FloatingBoundaryProvider boundary={floatingBoundary}>
          <EditorToolbar>
            <div
              className="text-sm font-medium"
              data-slot="editor-header-language"
            >
              YAML
            </div>

            <div className="flex-1" />

            <EditorTools
              editor={editorInstance}
              wordWrap={wordWrap}
              onWordWrapChange={setWordWrap}
            />
          </EditorToolbar>

          <div className="min-h-0 flex-1" data-slot="editor-content">
            {editorValue === null &&
            (query.isError || (query.isSuccess && !saved)) ? (
              <div className="p-4" role="alert">
                <p>
                  {query.isError ? m.dns_read_failed() : m.dns_read_missing()}
                </p>
                <ActionButton
                  disabled={query.isFetching}
                  onClick={() => void query.refetch()}
                >
                  {m.webui_retry()}
                </ActionButton>
              </div>
            ) : editorValue === null ? (
              <LoadingSkeleton />
            ) : (
              <MonacoEditor
                className="h-full w-full"
                language="yaml"
                value={editorValue}
                theme={monacoTheme}
                loading={<LoadingSkeleton />}
                onMount={setEditorInstance}
                onChange={(value) => setEditorValue(value ?? '')}
                onValidate={setMarkers}
                options={{
                  readOnly: readOnly || upsert.isPending,
                  minimap: { enabled: false },
                  wordWrap: wordWrap ? 'on' : 'off',
                  automaticLayout: true,
                  tabSize: 2,
                  fontFamily: getMonacoFontFamily(clientOs),
                }}
              />
            )}
          </div>

          <EditorFooter
            status={<EditorStatus editor={editorInstance} markers={markers} />}
          >
            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.close}>
              <ActionButton onClick={handleCancel}>
                {m.common_cancel()}
              </ActionButton>
            </ShortcutTooltip>

            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.apply}>
              <ActionButton
                className="px-5"
                variant="flat"
                disabled={readOnly || !saved || upsert.isPending}
                onClick={() => handleSave(false)}
              >
                {m.common_apply()}
              </ActionButton>
            </ShortcutTooltip>

            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.save}>
              <ActionButton
                className="px-5"
                variant="flat"
                disabled={readOnly || !saved || upsert.isPending}
                onClick={() => handleSave(true)}
              >
                {m.common_save()}
              </ActionButton>
            </ShortcutTooltip>
          </EditorFooter>
        </FloatingBoundaryProvider>
      </div>
    </>
  );
}

import '@/services/monaco';
import MonacoEditor from '@monaco-editor/react';
import { createFileRoute } from '@tanstack/react-router';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { ask } from '@tauri-apps/plugin-dialog';
import type { editor } from 'monaco-editor';
import { useEffect, useState } from 'react';
import { isMacOS, OS } from '@/consts';
import useCustomCss from '@/hooks/use-custom-css';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { LEGACY_CUSTOM_CSS_ITEM_ID } from '@/utils/custom-css-items';
import { registerCssDataSlotCompletion } from '@/utils/monaco-css';
import { message } from '@/utils/notification';
import ActionButton from '../_modules/action-button';
import { EditorFooter } from '../_modules/footer';
import Header from '../_modules/header';
import { EDITOR_SHORTCUTS, useShortcuts } from '../_modules/shortcuts';
import { EditorStatus } from '../_modules/status';
import {
  EditorToolbar,
  EditorTools,
  ShortcutTooltip,
} from '../_modules/toolbar';
import { useMonacoTheme } from '../_modules/use-monaco-theme';
import { getMonacoFontFamily } from '../_modules/utils';

const currentWindow = getCurrentWebviewWindow();

export const Route = createFileRoute('/(editor)/editor/css/')({
  component: RouteComponent,
  validateSearch: (search: Record<string, unknown>) => ({
    uid:
      typeof search.uid === 'string' ? search.uid : LEGACY_CUSTOM_CSS_ITEM_ID,
  }),
});

function RouteComponent() {
  const monacoTheme = useMonacoTheme();
  const customCss = useCustomCss();
  const { uid } = Route.useSearch();
  const item = customCss.state.items.find((item) => item.id === uid);
  const ready =
    customCss.isMigrated &&
    !customCss.isLoading &&
    !customCss.readError &&
    Boolean(item);
  const [editorValue, setEditorValue] = useState('');
  const [initialized, setInitialized] = useState(false);
  const [savedValue, setSavedValue] = useState('');
  const [editorInstance, setEditorInstance] =
    useState<editor.IStandaloneCodeEditor | null>(null);
  const [markers, setMarkers] = useState<editor.IMarker[]>([]);
  const [wordWrap, setWordWrap] = useState(true);
  const isDirty = initialized && editorValue !== savedValue;

  useEffect(() => {
    if (!initialized && ready && item) {
      setEditorValue(item.source);
      setSavedValue(item.source);
      setInitialized(true);
    }
  }, [item, ready, initialized]);

  const handleSave = useLockFn(async (close?: boolean) => {
    try {
      if (!initialized || !ready) return;
      await customCss.saveSource(uid, editorValue);
      setSavedValue(editorValue);
      if (close) {
        await currentWindow.close();
      }
    } catch {
      await message(m.custom_css_save_error(), { kind: 'error' });
    }
  });

  const handleClear = useLockFn(async () => {
    if (!initialized || !ready) return;
    try {
      await customCss.saveSource(uid, '');
      setEditorValue('');
      setSavedValue('');
    } catch {
      await message(m.custom_css_save_error(), { kind: 'error' });
    }
  });

  const handleBeforeClose = useLockFn(
    async () =>
      !isDirty ||
      (await ask(m.editor_before_close_message(), { kind: 'warning' })),
  );
  const handleCancel = useLockFn(async () => {
    if (await handleBeforeClose()) await currentWindow.close();
  });
  useShortcuts(
    [
      [EDITOR_SHORTCUTS.apply, () => void handleSave(false)],
      [EDITOR_SHORTCUTS.save, () => void handleSave(true)],
      [EDITOR_SHORTCUTS.close, () => void handleCancel()],
      [EDITOR_SHORTCUTS.wordWrap, () => setWordWrap((value) => !value)],
    ],
    isMacOS,
  );

  return (
    <>
      <Header
        title={item ? `${item.name}.less` : 'CSS Editor'}
        dirty={isDirty}
        beforeClose={handleBeforeClose}
      />
      <EditorToolbar>
        <div className="text-sm font-medium" data-slot="editor-header-language">
          LESS
        </div>
        <div className="flex-1" />
        <EditorTools
          editor={editorInstance}
          wordWrap={wordWrap}
          onWordWrapChange={setWordWrap}
        />
      </EditorToolbar>

      <div className="min-h-0 flex-1" data-slot="editor-content">
        <MonacoEditor
          className="h-full w-full"
          language="less"
          path={`file:///custom-css/${encodeURIComponent(uid)}.less`}
          value={editorValue}
          theme={monacoTheme}
          beforeMount={registerCssDataSlotCompletion}
          onMount={setEditorInstance}
          onValidate={setMarkers}
          onChange={(value) => setEditorValue(value ?? '')}
          options={{
            readOnly: !initialized || !ready,
            minimap: { enabled: false },
            wordWrap: wordWrap ? 'on' : 'off',
            automaticLayout: true,
            fontFamily: getMonacoFontFamily(OS),
            quickSuggestions: { strings: true, comments: false, other: true },
          }}
        />
      </div>

      <EditorFooter>
        <EditorStatus editor={editorInstance} markers={markers} />
        <ActionButton
          data-slot="editor-css-clear"
          disabled={!initialized || !ready}
          onClick={() => void handleClear()}
        >
          {m.common_clear()}
        </ActionButton>

        <div className="flex-1" />

        <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.close}>
          <ActionButton
            data-slot="editor-css-cancel"
            onClick={() => void handleCancel()}
          >
            {m.common_cancel()}
          </ActionButton>
        </ShortcutTooltip>

        <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.apply}>
          <ActionButton
            className="px-5"
            variant="flat"
            data-slot="editor-css-apply"
            disabled={!initialized || !ready}
            onClick={() => void handleSave(false)}
          >
            {m.common_apply()}
          </ActionButton>
        </ShortcutTooltip>

        <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.save}>
          <ActionButton
            className="px-5"
            variant="flat"
            data-slot="editor-css-save"
            disabled={!initialized || !ready}
            onClick={() => void handleSave(true)}
          >
            {m.common_save()}
          </ActionButton>
        </ShortcutTooltip>
      </EditorFooter>
    </>
  );
}

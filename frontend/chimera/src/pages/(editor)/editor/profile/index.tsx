import {
  isTransformItem,
  useProfileContent,
  useRuntimeTransformDiagnostics,
} from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { ask } from '@tauri-apps/plugin-dialog';
import type { editor } from 'monaco-editor';
import { useCallback, useState } from 'react';
import ProfileMonacoViewer from '@/components/profiles/profile-monaco-viewer';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { isMacOS } from '@/consts';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import ActionButton from '../_modules/action-button';
import Chip from '../_modules/chip';
import { EditorFooter } from '../_modules/footer';
import Header from '../_modules/header';
import { useCurrentProfile, useDraft } from '../_modules/hooks';
import LoadingSkeleton from '../_modules/loading-skeleton';
import { EDITOR_SHORTCUTS, useShortcuts } from '../_modules/shortcuts';
import { EditorStatus, hasErrors } from '../_modules/status';
import {
  EditorToolbar,
  EditorTools,
  ShortcutTooltip,
} from '../_modules/toolbar';

const currentWindow = getCurrentWebviewWindow();

export const Route = createFileRoute('/(editor)/editor/profile/')({
  component: RouteComponent,
  validateSearch: (search): { uid: string } => ({
    uid: typeof search.uid === 'string' ? search.uid : '',
  }),
});

function RouteComponent() {
  const { uid } = Route.useSearch();
  return <ProfileEditor key={uid} uid={uid} />;
}

function ProfileEditor({ uid }: { uid: string }) {
  const profiles = useCurrentProfile(uid);
  const content = useProfileContent(uid);
  const profile = profiles.data;
  const isTransform = profile ? isTransformItem(profile) : false;
  const diagnostics = useRuntimeTransformDiagnostics(isTransform);
  const transform =
    profile?.type === 'transform' ? profile.transform : undefined;
  const runtimeFailure =
    diagnostics.data?.failure?.transform_uid === uid
      ? diagnostics.data.failure
      : null;
  const readOnly = profile?.readOnly ?? true;
  const language = profile?.language ?? 'yaml';
  const schemaType = profile?.schemaType;
  const [markers, setMarkers] = useState<editor.IMarker[]>([]);
  const [editorInstance, setEditorInstance] =
    useState<editor.IStandaloneCodeEditor | null>(null);
  const [wordWrap, setWordWrap] = useState(false);
  const [editorValue, setEditorValue] = useDraft(content.query.data);

  const dirty =
    editorValue !== undefined &&
    content.query.data !== undefined &&
    editorValue !== content.query.data;

  const confirmDirtyClose = useCallback(async () => {
    if (!dirty) return true;
    return ask(m.editor_before_close_message(), { kind: 'warning' });
  }, [dirty]);

  const beforeClose = useCallback(async () => {
    return confirmDirtyClose();
  }, [confirmDirtyClose]);

  const saveTask = useBlockTask(
    `save-profile-content-${uid}`,
    async (close: boolean) => {
      if (
        readOnly ||
        editorValue === undefined ||
        !dirty ||
        !profile ||
        content.query.isError
      ) {
        return;
      }
      if (hasErrors(markers)) {
        await message(m.editor_validate_error_message(), {
          title: m.common_error(),
          kind: 'error',
        });
        return;
      }

      try {
        const outcome = await content.upsert.mutateAsync(editorValue);
        if (outcome?.status === 'committed_degraded') {
          await diagnostics.refetch();
          return;
        }
        if (close) await currentWindow.close();
      } catch (error) {
        await diagnostics.refetch();
        await message(m.editor_save_failed({ error: formatError(error) }), {
          error,
          title: m.common_error(),
          kind: 'error',
        });
      }
    },
  );
  const save = useLockFn(saveTask.execute);

  const cancel = useLockFn(async () => {
    if (!(await confirmDirtyClose())) return;
    await currentWindow.close();
  });

  const reset = useCallback(() => {
    setEditorValue(content.query.data ?? '');
  }, [content.query.data, setEditorValue]);

  useShortcuts(
    [
      [EDITOR_SHORTCUTS.apply, () => void save(false)],
      [EDITOR_SHORTCUTS.save, () => void save(true)],
      [EDITOR_SHORTCUTS.close, () => void cancel()],
      [EDITOR_SHORTCUTS.wordWrap, () => setWordWrap((value) => !value)],
    ],
    isMacOS,
  );
  const loading = profiles.isLoading || content.query.isLoading;
  const error = profiles.error ?? content.query.error;

  return (
    <>
      <Header
        title={profile && `${profile.name}.${profile.extension}`}
        dirty={dirty}
        beforeClose={beforeClose}
      />

      {loading ? (
        <LoadingSkeleton />
      ) : !profile || error ? (
        <div className="text-error grid min-h-0 flex-1 place-items-center p-4 text-sm">
          {error ? formatError(error) : `Profile not found: ${uid}`}
        </div>
      ) : (
        <>
          <EditorToolbar>
            <div
              className="text-sm font-medium"
              data-slot="editor-header-language"
            >
              {language === 'yaml'
                ? 'YAML'
                : language === 'lua'
                  ? 'Lua'
                  : 'JavaScript'}
            </div>
            {readOnly && (
              <Chip className="bg-surface/60 dark:bg-primary-container">
                {m.editor_read_only_chip()}
              </Chip>
            )}
            <div className="flex-1" />
            <EditorTools
              editor={editorInstance}
              readOnly={readOnly}
              canFormat={language !== 'lua'}
              wordWrap={wordWrap}
              onWordWrapChange={setWordWrap}
            />
          </EditorToolbar>

          <div className="min-h-0 flex-1" data-slot="editor-content">
            <ProfileMonacoViewer
              className="h-full w-full"
              value={editorValue}
              language={language}
              schemaType={schemaType}
              modelPath={profile.virtualPath}
              readonly={readOnly}
              onChange={setEditorValue}
              onValidate={setMarkers}
              onMount={setEditorInstance}
              wordWrap={wordWrap}
            />
          </div>

          {runtimeFailure && (
            <div
              className="border-error/40 text-error bg-error-container/20 mx-3 mb-2 max-h-28 shrink-0 overflow-y-auto rounded-xl border px-3 py-2 text-xs"
              data-slot="profile-editor-runtime-failure"
              data-attempt-revision={runtimeFailure.attempt_revision}
              data-script-type={runtimeFailure.script_type ?? undefined}
            >
              <p className="font-medium">
                {m.common_error()} ·{' '}
                {transform?.type === 'overlay'
                  ? m.profile_merge_label()
                  : transform?.type === 'script' && transform.runtime === 'lua'
                    ? m.profile_lua_label()
                    : m.profile_javascript_label()}{' '}
                · r{runtimeFailure.attempt_revision}
              </p>
              <p className="mt-1 font-mono break-words opacity-80">
                {runtimeFailure.message}
              </p>
            </div>
          )}

          <EditorFooter
            status={<EditorStatus editor={editorInstance} markers={markers} />}
          >
            <ActionButton disabled={!dirty || readOnly} onClick={reset}>
              {m.common_reset()}
            </ActionButton>
            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.close}>
              <ActionButton
                data-slot="profile-editor-cancel"
                onClick={() => void cancel()}
              >
                {m.common_cancel()}
              </ActionButton>
            </ShortcutTooltip>
            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.apply}>
              <ActionButton
                variant="flat"
                disabled={!dirty || readOnly}
                loading={saveTask.isPending}
                onClick={() => void save(false)}
              >
                {m.common_apply()}
              </ActionButton>
            </ShortcutTooltip>
            <ShortcutTooltip shortcut={EDITOR_SHORTCUTS.save}>
              <ActionButton
                variant="flat"
                disabled={!dirty || readOnly}
                loading={saveTask.isPending}
                data-slot="profile-editor-save"
                onClick={() => void save(true)}
              >
                {m.common_save()}
              </ActionButton>
            </ShortcutTooltip>
          </EditorFooter>
        </>
      )}
    </>
  );
}

import { openThat } from '@chimera/interface';
import { cn } from '@chimera/ui';
import MonacoEditor from '@monaco-editor/react';
import * as monaco from 'monaco-editor';
import { nanoid } from 'nanoid';
import { useCallback, useMemo, useRef } from 'react';
import { OS } from '@/consts';
import { useMonacoTheme } from '@/pages/(editor)/editor/_modules/use-monaco-theme';
import {
  beforeEditorMount,
  getMonacoFontFamily,
} from '@/pages/(editor)/editor/_modules/utils';

type IMarker = monaco.editor.IMarker;
type IStandaloneCodeEditor = monaco.editor.IStandaloneCodeEditor;

export interface ProfileMonacoViewProps {
  value?: string;
  onChange?: (value: string) => void;
  language?: string;
  className?: string;
  readonly?: boolean;
  schemaType?: 'clash' | 'merge';
  onValidate?: (markers: IMarker[]) => void;
  onMount?: (instance: IStandaloneCodeEditor) => void;
  wordWrap?: boolean;
  modelPath?: string;
}

export interface ProfileMonacoViewRef {
  getValue: () => string | undefined;
}

export default function ProfileMonacoViewer({
  value,
  language,
  readonly = false,
  schemaType,
  className,
  onValidate,
  onMount,
  wordWrap = false,
  modelPath,
  ...others
}: ProfileMonacoViewProps) {
  const theme = useMonacoTheme();

  const path = useMemo(
    () => `${nanoid()}.${schemaType ? `${schemaType}.` : ''}${language}`,
    [schemaType, language],
  );

  const editorRef = useRef<IStandaloneCodeEditor | null>(null);

  const onChange = useCallback(
    (value: string | undefined) => {
      if (value !== undefined && others.onChange) {
        others.onChange(value);
      }
    },
    [others],
  );

  const handleEditorDidMount = useCallback(
    (editor: IStandaloneCodeEditor, _monaco: typeof monaco) => {
      editorRef.current = editor;
      onMount?.(editor);

      // Enable URL detection and handling
      editor.onMouseDown((e) => {
        const position = e.target.position;
        if (!position) return;

        // Get the model
        const model = editor.getModel();
        if (!model) return;

        // Get the word at the clicked position
        const wordAtPosition = model.getWordAtPosition(position);
        if (!wordAtPosition) return;

        // More comprehensive URL regex pattern
        const urlRegex = /\b(?:https?:\/\/|www\.)[^\s<>"']*[^<>\s"',.!?]/gi;

        // Check if the clicked word is part of a URL
        const lineContent = model.getLineContent(position.lineNumber);
        let match;

        while ((match = urlRegex.exec(lineContent)) !== null) {
          const urlStart = match.index + 1;
          const urlEnd = urlStart + match[0].length;

          // Check if the click position is within the URL
          if (position.column >= urlStart && position.column <= urlEnd) {
            // Only handle Ctrl+Click or Cmd+Click
            if (e.event.ctrlKey || e.event.metaKey) {
              // Add protocol if missing (for www. URLs)
              const url = match[0].startsWith('http')
                ? match[0]
                : `https://${match[0]}`;
              openThat(url);
              e.event.preventDefault();
              break;
            }
          }
        }
      });
    },
    [onMount],
  );

  return (
    <MonacoEditor
      className={cn(className)}
      value={value}
      language={language}
      path={modelPath ?? path}
      theme={theme}
      beforeMount={beforeEditorMount}
      onMount={handleEditorDidMount}
      onChange={onChange}
      onValidate={onValidate}
      options={{
        readOnly: readonly,
        wordWrap: wordWrap ? 'on' : 'off',
        mouseWheelZoom: true,
        renderValidationDecorations: 'on',
        tabSize: language === 'yaml' ? 2 : 4,
        minimap: { enabled: false },
        automaticLayout: true,
        fontLigatures: true,
        smoothScrolling: true,
        fontFamily: getMonacoFontFamily(OS),
        quickSuggestions: {
          strings: true,
          comments: true,
          other: true,
        },
      }}
    />
  );
}

import { isTauri } from '@chimera/interface';
import { CopyButton } from '@chimera/ui/copy-button';
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from '@chimera/ui/item-group';
import { useState, type ReactNode } from 'react';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';

/** Copies a command and confirms it with `copiedMessage`, or reports why it could not. */
export function CommandCopyButton({
  command,
  copiedMessage,
}: {
  command: string;
  copiedMessage: string;
}) {
  const [failure, setFailure] = useState<string | null>(null);
  return (
    <>
      {failure && (
        <span className="text-error text-sm" role="alert">
          {failure}
        </span>
      )}
      <CopyButton
        variant="stroked"
        copyLabel={m.common_copy()}
        copiedLabel={copiedMessage}
        onCopy={async () => {
          setFailure(null);
          if (isTauri()) {
            const { writeText } =
              await import('@tauri-apps/plugin-clipboard-manager');
            await writeText(command);
          } else {
            await navigator.clipboard.writeText(command);
          }
        }}
        onCopyError={(error) => {
          setFailure(formatError(error));
        }}
      >
        {m.common_copy()}
      </CopyButton>
    </>
  );
}

/**
 * Text the user runs or pastes somewhere else: what it is for, then the text and a button that
 * copies it. `children` are notes shown between the description and the text.
 */
export default function CommandCard({
  title,
  description,
  command,
  copiedMessage,
  children,
  'data-slot': slot,
}: {
  title: string;
  description?: string;
  command: string;
  copiedMessage: string;
  children?: ReactNode;
  'data-slot': string;
}) {
  return (
    <Item data-slot={slot}>
      <ItemContent className="gap-3">
        <div className="flex flex-col gap-0.5">
          <ItemTitle>{title}</ItemTitle>

          {description != null && (
            <ItemDescription>{description}</ItemDescription>
          )}

          {children}
        </div>

        <div className="bg-surface-variant/50 rounded-2xl p-4 select-text">
          {/* Long paths and prompts wrap; the copied text keeps its own line breaks. */}
          <pre
            data-slot="command-card-code"
            className="font-mono text-xs leading-5 wrap-anywhere whitespace-pre-wrap"
          >
            {command}
          </pre>
        </div>

        <div className="flex justify-end">
          <CommandCopyButton command={command} copiedMessage={copiedMessage} />
        </div>
      </ItemContent>
    </Item>
  );
}

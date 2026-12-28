import { commands, unwrapResult } from '@chimera/interface';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@chimera/ui/alert-dialog';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { cn } from '@chimera/utils';
import ContentCopyRounded from '~icons/material-symbols/content-copy-rounded';
import { useState } from 'react';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { writeClipboardText } from '@/utils/clipboard';
import type { Feedback } from '../providers/feedback-provider';

export function ErrorDetailsDialog({
  feedback,
  onClose,
}: {
  feedback?: Feedback;
  onClose: () => void;
}) {
  const [result, setResult] = useState<{
    feedback: Feedback;
    text: string;
    failed: boolean;
  }>();
  async function perform(
    current: Feedback,
    action: () => Promise<unknown>,
    close: boolean,
  ) {
    try {
      await action();
      if (close) onClose();
      else {
        setResult({
          feedback: current,
          text: m.activity_copied(),
          failed: false,
        });
      }
    } catch (error) {
      setResult({ feedback: current, text: formatError(error), failed: true });
    }
  }
  return (
    <AlertDialog
      open={!!feedback}
      onOpenChange={(open) => {
        if (!open) {
          setResult(undefined);
          onClose();
        }
      }}
    >
      <AlertDialogContent tone="destructive" data-slot="error-details-dialog">
        <AlertDialogHeader className="min-h-0 shrink">
          <AlertDialogTitle className="shrink-0">
            {m.common_details()}
          </AlertDialogTitle>
          <AlertDialogDescription
            tabIndex={0}
            className="focus-visible:outline-primary min-h-0 overflow-y-auto overscroll-contain wrap-anywhere whitespace-pre-wrap select-text focus-visible:outline-2 focus-visible:-outline-offset-2"
          >
            {feedback?.message}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {/* Desktop messages can already include the complete copyable detail. */}
        {feedback?.details && !feedback.message.includes(feedback.details) && (
          <ScrollArea className="max-h-[40dvh] min-h-0">
            <pre className="px-4 py-2 text-sm wrap-anywhere whitespace-pre-wrap select-text">
              {feedback.details}
            </pre>
          </ScrollArea>
        )}
        {result &&
          result.feedback.details === feedback?.details &&
          result.feedback.candidate === feedback?.candidate && (
            <p
              role="status"
              tabIndex={result.failed ? 0 : undefined}
              className={cn(
                'max-h-[20dvh] shrink-0 overflow-y-auto overscroll-contain px-4 py-2 wrap-anywhere',
                result.failed ? 'text-error' : 'text-primary',
              )}
            >
              {result.text}
            </p>
          )}
        <AlertDialogFooter>
          {feedback?.details && (
            <AlertDialogAction
              variant="basic"
              icon
              aria-label={m.common_copy_error_details()}
              title={m.common_copy_error_details()}
              onClick={(event) => {
                event.preventDefault();
                return perform(
                  feedback,
                  () => writeClipboardText(feedback.details!),
                  false,
                );
              }}
            >
              <ContentCopyRounded className="size-5" aria-hidden />
            </AlertDialogAction>
          )}
          <div className="flex-1" />
          <AlertDialogCancel>{m.common_close()}</AlertDialogCancel>
          {feedback?.candidate && (
            <AlertDialogAction
              data-slot="inspect-candidate-view"
              onClick={(event) => {
                event.preventDefault();
                return perform(
                  feedback,
                  async () =>
                    unwrapResult(
                      await commands.openCandidateConfigWindow(
                        feedback.candidate!,
                      ),
                    ),
                  true,
                );
              }}
            >
              {m.inspect_candidate_view()}
            </AlertDialogAction>
          )}
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

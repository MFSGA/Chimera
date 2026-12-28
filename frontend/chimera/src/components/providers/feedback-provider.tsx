import { isTauri } from '@chimera/interface';
import { useToast } from '@chimera/ui/toast';
import { useEffect, useState, type PropsWithChildren } from 'react';
import * as m from '@/paraglide/messages';
import { usePublish } from '../activity/activity-provider';
import { ErrorDetailsDialog } from '../activity/error-details-dialog';

export interface Feedback {
  kind: 'error' | 'warning';
  message: string;
  title?: string;
  details?: string;
  candidate?: string;
  /** Keep a modal editor open, with the details above its focus trap. */
  modal?: boolean;
}

const FEEDBACK = 'chimera:feedback';

// Other messages still use the desktop's existing dialog. A caller without
// a mounted host must also keep that fallback.
export function requestFeedback(detail: Feedback) {
  if (!isTauri() || !detail.candidate) return false;
  return !window.dispatchEvent(
    new CustomEvent(FEEDBACK, { detail, cancelable: true }),
  );
}

export function FeedbackProvider({ children }: PropsWithChildren) {
  const publish = usePublish();
  const { snackbar } = useToast();
  const [details, setDetails] = useState<Feedback>();
  useEffect(() => {
    const show = (event: Event) => {
      const request = (event as CustomEvent<Feedback>).detail;
      event.preventDefault();
      publish({
        type: 'upsert',
        notice: {
          key: 'feedback:' + request.candidate,
          source: 'config',
          severity: request.kind,
          title: { text: request.message },
          detail: request.details,
          candidate: request.candidate,
          actions: [{ kind: 'details' }],
          silent: true,
        },
      });
      if (request.modal) {
        setDetails(request);
        return;
      }
      snackbar({
        message: request.message,
        tone: 'error',
        actionLabel: m.common_details(),
        onAction: () => setDetails(request),
      });
    };
    window.addEventListener(FEEDBACK, show);
    return () => window.removeEventListener(FEEDBACK, show);
  }, [snackbar, publish]);
  return (
    <>
      {children}
      <ErrorDetailsDialog
        feedback={details}
        onClose={() =>
          setDetails((current) => (current === details ? undefined : current))
        }
      />
    </>
  );
}

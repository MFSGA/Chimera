import { Button } from '@chimera/ui/button';
import { useState } from 'react';
import * as m from '@/paraglide/messages';
import { translate } from './activity-messages';
import { ErrorDetailsDialog } from './error-details-dialog';
import type { Notice } from './types';

export function ActivityAction({ notice }: { notice: Notice }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        className="h-8 shrink-0 px-3"
        variant="tonal"
        onClick={() => setOpen(true)}
      >
        {m.common_details()}
      </Button>
      <ErrorDetailsDialog
        feedback={
          open
            ? {
                message: translate(notice.title),
                kind: notice.severity === 'warning' ? 'warning' : 'error',
                candidate: notice.candidate,
                details: notice.detail,
              }
            : undefined
        }
        onClose={() => setOpen(false)}
      />
    </>
  );
}

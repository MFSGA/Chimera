import { BasePage } from '@chimera/ui';
import { createFileRoute } from '@tanstack/react-router';
import { lazy, Suspense, useState } from 'react';
import LogHeader from '@/components/logs/log-header';
import { LogProvider } from '@/components/logs/log-provider';
import * as m from '@/paraglide/messages';

const LogPageComponent = lazy(() => import('@/components/logs/log-page'));

export const Route = createFileRoute('/(legacy)/logs')({
  component: LogRoutePage,
});

function LogRoutePage() {
  const [viewportElement, setViewportElement] = useState<HTMLDivElement | null>(
    null,
  );

  return (
    <LogProvider>
      <BasePage
        full
        title={m.navbar_label_logs()}
        header={<LogHeader />}
        viewportRef={setViewportElement}
      >
        <Suspense fallback={null}>
          <LogPageComponent viewportElement={viewportElement} />
        </Suspense>
      </BasePage>
    </LogProvider>
  );
}

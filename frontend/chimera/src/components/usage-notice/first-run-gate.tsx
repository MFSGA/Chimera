import {
  createCommandTransport,
  detectRuntime,
  nativeCommands as rpc,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { EmptyState } from '@chimera/ui/empty-state';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { useQuery } from '@tanstack/react-query';
import ShieldRounded from '~icons/material-symbols/shield-rounded';
import { PropsWithChildren, useEffect, useState } from 'react';
import {
  DefaultHeader,
  MacOSHeader,
} from '@/components/window/system-titlebar';
import { isMacOS } from '@/consts';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { windowBoot } from '@/utils/window-boot';

function useUsageNoticeRequired() {
  return useQuery({
    queryKey: ['get_usage_notice_required'],
    initialData: windowBoot.state?.usage_notice_required,
    queryFn: () =>
      createCommandTransport().invoke<boolean>('get_usage_notice_required'),
    refetchInterval: (query) => (query.state.data === true ? 3000 : false),
  });
}

function GateFrame({ children }: PropsWithChildren) {
  const platform = detectRuntime().platform;
  const Header = isMacOS ? MacOSHeader : DefaultHeader;
  return (
    <div
      data-slot="first-run-gate"
      className="bg-surface-container-low text-on-surface dark:bg-surface flex h-dvh min-w-0 flex-col"
    >
      {platform.surface === 'desktop' && (
        <Header>
          <span data-tauri-drag-region className="text-sm font-medium">
            Clash Chimera
          </span>
        </Header>
      )}
      <main className="flex min-h-0 flex-1 flex-col">
        <ScrollArea className="min-h-0 flex-1">
          <div className="flex min-h-full items-center justify-center p-4">
            {children}
          </div>
        </ScrollArea>
      </main>
    </div>
  );
}

export function FirstRunGate({ children }: PropsWithChildren) {
  const required = useUsageNoticeRequired();
  const platform = detectRuntime().platform;

  const [entryFailed, setEntryFailed] = useState(false);
  const continueSetup = useLockFn(async () => {
    setEntryFailed(false);
    try {
      await rpc.createMainWindow();
    } catch (error) {
      console.error('[first-run] failed to open first-run setup', error);
      setEntryFailed(true);
    }
  });

  useEffect(() => {
    if (required.error) {
      console.error(
        '[first-run] failed to query the entry gate',
        required.error,
      );
    }
  }, [required.error]);

  // A confirmed gate decision survives a failed refresh in this host session.
  if (required.data === false) return children;
  if (required.isError) {
    return (
      <GateFrame>
        <EmptyState
          message={
            <span role="alert">{m.first_run_notice_status_failed()}</span>
          }
        >
          <Button
            type="button"
            variant="stroked"
            onClick={() => required.refetch()}
          >
            {m.first_run_notice_retry()}
          </Button>
        </EmptyState>
      </GateFrame>
    );
  }
  if (required.isPending) {
    return (
      <GateFrame>
        <progress />
      </GateFrame>
    );
  }
  return (
    <GateFrame>
      <EmptyState
        icon={ShieldRounded}
        className="max-w-xl"
        message={
          <h1 className="text-on-surface text-xl font-semibold">
            {m.first_run_gate_browser()}
          </h1>
        }
        description={m.first_run_gate_description()}
      >
        {platform.surface === 'desktop' && (
          <Button
            type="button"
            variant="flat"
            className="min-h-12"
            onClick={continueSetup}
          >
            {m.first_run_gate_desktop_action()}
          </Button>
        )}
        {entryFailed && (
          <p role="alert" className="text-error text-sm">
            {m.first_run_gate_desktop_failed()}
          </p>
        )}
      </EmptyState>
    </GateFrame>
  );
}

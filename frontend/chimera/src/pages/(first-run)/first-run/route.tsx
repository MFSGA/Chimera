import { detectRuntime } from '@chimera/interface';
import { createFileRoute, Navigate, Outlet } from '@tanstack/react-router';
import {
  DefaultHeader,
  MacOSHeader,
} from '@/components/window/system-titlebar';
import { isMacOS } from '@/consts';
import { FirstRunLanguage } from './_modules/first-run-language';

export const Route = createFileRoute('/(first-run)/first-run')({
  component: FirstRunLayout,
});

function FirstRunLayout() {
  const platform = detectRuntime().platform;
  if (platform.surface !== 'desktop') {
    return <Navigate to="/main" replace />;
  }
  const title = (
    <span data-tauri-drag-region className="truncate text-sm font-medium">
      Clash Chimera
    </span>
  );
  return (
    <div
      data-slot="first-run-window"
      className="bg-surface-container-low text-on-surface dark:bg-surface flex h-dvh min-w-0 flex-col"
    >
      {isMacOS ? (
        <MacOSHeader className="shrink-0">{title}</MacOSHeader>
      ) : (
        <DefaultHeader className="shrink-0">{title}</DefaultHeader>
      )}
      <header
        data-slot="first-run-brand"
        className="mx-auto flex w-full max-w-[520px] shrink-0 flex-wrap items-center justify-between gap-3 px-4 py-3 sm:py-4"
      >
        <div className="flex min-w-0 items-center gap-3">
          <span className="text-base font-semibold">Clash Chimera</span>
        </div>
        <FirstRunLanguage />
      </header>
      {/* The first phase has one step; leaving this window is owned by the backend. */}
      <Outlet />
    </div>
  );
}

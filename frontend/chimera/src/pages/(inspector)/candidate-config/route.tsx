import { createFileRoute, Outlet } from '@tanstack/react-router';
import {
  DefaultHeader,
  MacOSHeader,
} from '@/components/window/system-titlebar';
import WindowTitle from '@/components/window/window-title';
import { isMacOS } from '@/consts';
import * as m from '@/paraglide/messages';

export const Route = createFileRoute('/(inspector)/candidate-config')({
  component: CandidateConfigLayout,
});

function CandidateConfigLayout() {
  const Header = isMacOS ? MacOSHeader : DefaultHeader;

  return (
    <div
      data-slot="candidate-config-window"
      className="bg-background/30 flex h-dvh min-w-0 flex-col overflow-hidden"
    >
      <Header
        className="shrink-0"
        {...(isMacOS ? {} : { hiddenAlwaysOnTop: true })}
      >
        <WindowTitle className="min-w-0">
          <span
            className="text-on-surface min-w-0 truncate text-base font-bold"
            data-tauri-drag-region
          >
            {m.inspect_candidate_title()}
          </span>
        </WindowTitle>
      </Header>

      <div
        className="relative flex min-h-0 flex-1 flex-col"
        data-slot="app-floating-boundary"
      >
        <Outlet />
      </div>
    </div>
  );
}

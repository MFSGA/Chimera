import { createFileRoute, Outlet } from '@tanstack/react-router';
import {
  DefaultHeader,
  MacOSHeader,
} from '@/components/window/system-titlebar';
import { isMacOS } from '@/consts';
import { m } from '@/paraglide/messages';

export const Route = createFileRoute('/(inspector)/candidate-config')({
  component: CandidateConfigLayout,
});
function CandidateConfigLayout() {
  const Header = isMacOS ? MacOSHeader : DefaultHeader;
  return (
    <div className="bg-background flex h-dvh min-w-0 flex-col">
      <Header>
        <span data-tauri-drag-region>{m.inspect_candidate_title()}</span>
      </Header>
      <Outlet />
    </div>
  );
}

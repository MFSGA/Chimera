import { Menubar, menubarTriggerVariants } from '@chimera/ui/menubar';
import { cn } from '@chimera/utils';
import { Link } from '@tanstack/react-router';
import { ComponentProps } from 'react';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import { Action as AboutAction } from '@/pages/(main)/main/settings/about/route';
import * as m from '@/paraglide/messages';
import HeaderFileAction from './header-file-action';
import HeaderHelpAction from './header-help-action';
import HeaderSettingsAction from './header-settings-action';

const UpdateButton = () => {
  const { hasNewVersion } = useChimeraUpdate();

  if (!hasNewVersion) {
    return null;
  }

  return (
    <div className="relative">
      <Link
        to="/main/settings/about"
        search={{ action: AboutAction.NEED_UPDATE }}
        className={cn(menubarTriggerVariants(), 'min-h-8 py-1')}
      >
        {m.header_new_version()}
      </Link>

      <span className="bg-on-error-container absolute top-1 right-0.5 size-1.5 rounded-full" />

      <span
        className={cn(
          'absolute top-1 right-0.5 size-1.5 animate-ping rounded-full',
          'bg-on-error-container',
        )}
      />
    </div>
  );
};

export default function HeaderMenu({
  className,
  ...props
}: ComponentProps<'div'>) {
  return (
    <div
      data-slot="header-menu"
      className={cn('flex items-center gap-0.5', className)}
      {...props}
      data-tauri-drag-region
    >
      <Menubar loop className="gap-0.5 bg-transparent p-0">
        <HeaderFileAction />

        <HeaderSettingsAction />

        <HeaderHelpAction />
      </Menubar>

      <UpdateButton />
    </div>
  );
}

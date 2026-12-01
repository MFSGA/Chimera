import { type FolderId } from '@chimera/interface';
import {
  FabMenu,
  FabMenuContent,
  FabMenuItem,
  FabMenuTrigger,
} from '@chimera/ui/fab-menu';
import { Modal, ModalAnchor, useModal } from '@chimera/ui/modal';
import { cn } from '@chimera/utils';
import { useMatch, useNavigate } from '@tanstack/react-router';
import CloudDownloadRounded from '~icons/material-symbols/cloud-download-rounded';
import LinkRounded from '~icons/material-symbols/link-rounded';
import NoteStackAddRounded from '~icons/material-symbols/note-stack-add-rounded';
import StacksRounded from '~icons/material-symbols/stacks-rounded';
import UploadFileRounded from '~icons/material-symbols/upload-file-rounded';
import { useEffect, useMemo, useState } from 'react';
import * as m from '@/paraglide/messages';
import { Action, Route as IndexRoute } from '../$type/index';
import { Route as ProfilesRoute } from '../route';
import { ProfileType } from './consts';
import CreateProfileModal from './create-profile-modal';
import {
  CONFIG_KINDS,
  type CreateKind,
  type CreateSource,
} from './create-profile-schema';

const SOURCE_ITEMS = [
  {
    source: 'remote',
    icon: CloudDownloadRounded,
    label: () => m.profile_source_remote(),
  },
  {
    source: 'local',
    icon: UploadFileRounded,
    label: () => m.profile_source_local(),
  },
  {
    source: 'external',
    icon: LinkRounded,
    label: () => m.profile_source_external(),
  },
] as const satisfies readonly {
  source: CreateSource;
  icon: typeof NoteStackAddRounded;
  label: () => string;
}[];

export default function ImportButton({ folder }: { folder?: FolderId | null }) {
  const match = useMatch({ from: IndexRoute.id, shouldThrow: false });
  const type = match?.params.type;
  const action = match?.search.action;
  const { subscribeUrl, subscribeName, subscribeDesc } =
    ProfilesRoute.useSearch();
  const navigate = useNavigate();
  const initialValues = useMemo(
    () =>
      subscribeUrl
        ? {
            url: subscribeUrl,
            name: subscribeName ?? '',
            desc: subscribeDesc ?? '',
          }
        : undefined,
    [subscribeUrl, subscribeName, subscribeDesc],
  );
  const clearRequest = () => {
    if (!subscribeUrl && action !== Action.ImportLocalProfile) return;
    void navigate({
      replace: true,
      search: (previous: Record<string, unknown>) => ({
        ...previous,
        action: undefined,
        subscribeUrl: undefined,
        subscribeName: undefined,
        subscribeDesc: undefined,
      }),
    } as never);
  };
  const kind = subscribeUrl
    ? 'file'
    : type === ProfileType.JavaScript ||
        type === ProfileType.Lua ||
        type === ProfileType.Merge
      ? type
      : 'file';
  return (
    <Modal
      onOpenChange={(open) => {
        if (!open) clearRequest();
      }}
    >
      <ImportButtonContent
        kind={kind}
        folder={folder}
        localImportRequested={action === Action.ImportLocalProfile}
        initialValues={initialValues}
      />
    </Modal>
  );
}

function ImportButtonContent({
  kind,
  folder,
  localImportRequested = false,
  initialValues,
}: {
  /** Initial kind of the create modal. */
  kind: CreateKind;
  /** Folder a created Config joins; omitted creates it ungrouped. */
  folder?: FolderId | null;
  /** Opens the modal on the local-file source, e.g. from the tray action. */
  localImportRequested?: boolean;
  /** Called once the modal opened for `localImportRequested` closes. */
  initialValues?: { url: string; name: string; desc: string };
}) {
  const { setOpen } = useModal();

  const [source, setSource] = useState<CreateSource>(
    kind === 'file' ? 'remote' : 'local',
  );
  const [composition, setComposition] = useState(false);

  const isConfig = (CONFIG_KINDS as readonly CreateKind[]).includes(kind);

  useEffect(() => {
    if (!localImportRequested && !initialValues) {
      return;
    }

    // wait for the route transition before opening the modal
    const timeout = setTimeout(() => {
      setComposition(false);
      setSource(initialValues ? 'remote' : 'local');
      setOpen(true);
    }, 150);

    return () => {
      clearTimeout(timeout);
    };
  }, [localImportRequested, initialValues, setOpen]);

  return (
    <div
      data-slot="profile-import-button"
      className={cn(
        'absolute right-4 z-20 ml-auto w-fit',
        // The top position is calculated based on the viewport height and the heights of other components (header, tabs, etc.)
        // DO NOT change these values unless you know what you are doing
        'top-[calc(100vh-40px-64px-72px)]',
        'sm:top-[calc(100vh-40px-48px-72px)]',
        'transition-[bottom] duration-500',
        'group-data-[scroll-direction=down]/profiles-content:-bottom-18',
      )}
    >
      <FabMenu>
        <FabMenuContent>
          {SOURCE_ITEMS.map(({ source: item, icon: Icon, label }) => (
            <FabMenuItem
              key={item}
              data-slot={`profile-import-${item}-action`}
              aria-label={label()}
              icon={<Icon className="size-6" />}
              onSelect={() => {
                setComposition(false);
                setSource(item);
                setOpen(true);
              }}
            >
              {label()}
            </FabMenuItem>
          ))}

          {/* Compositions are Configs; transform lists have no such kind. */}
          {isConfig && (
            <FabMenuItem
              data-slot="profile-import-composition-action"
              aria-label={m.profile_kind_composition()}
              icon={<StacksRounded className="size-6" />}
              onSelect={() => {
                setComposition(true);
                setOpen(true);
              }}
            >
              {m.profile_kind_composition()}
            </FabMenuItem>
          )}
        </FabMenuContent>

        <ModalAnchor className="w-fit">
          <FabMenuTrigger
            icon={<NoteStackAddRounded className="size-6" />}
            aria-label={m.profile_import_title()}
            data-slot="profile-import-toggle"
          />
        </ModalAnchor>
      </FabMenu>

      <CreateProfileModal
        kind={composition ? 'composition' : kind}
        folder={folder}
        source={source}
        initialValues={initialValues}
      />
    </div>
  );
}

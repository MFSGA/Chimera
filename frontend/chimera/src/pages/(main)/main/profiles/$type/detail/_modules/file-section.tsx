import {
  commands,
  invokeMutation,
  isTauri,
  mutations,
  unwrapResult,
  type ProfileItem_Serialize,
} from '@chimera/interface';
import EditDocumentOutlineRounded from '~icons/material-symbols/edit-document-outline-rounded';
import FolderOpenOutlineRounded from '~icons/material-symbols/folder-open-outline-rounded';
import OpenInNewRounded from '~icons/material-symbols/open-in-new-rounded';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { hasMaterializedFile } from '../../../_modules/utils';
import { DetailRow, DetailSection } from './detail-section';
import { useShowInFileManager } from './use-show-in-file-manager';

/** The file the profile owns on disk. */
export default function FileSection({
  profile,
}: {
  profile: ProfileItem_Serialize;
}) {
  const task = useBlockTask(`open-profile-editor-${profile.uid}`, async () => {
    try {
      unwrapResult(await commands.createEditorWindow('profile', profile.uid));
    } catch (error) {
      await message(formatError(error), {
        title: m.common_error(),
        kind: 'error',
      });
    }
  });
  const editContent = useLockFn(task.execute);

  const isDesktop = isTauri();
  const showInFileManager = useShowInFileManager(profile);
  const openFile = useLockFn(async () => {
    try {
      await invokeMutation(mutations.openProfile, { uid: profile.uid });
    } catch (error) {
      await message(formatError(error), {
        title: m.profile_detail_open_file(),
        kind: 'error',
      });
    }
  });

  if (!hasMaterializedFile(profile)) {
    return null;
  }

  return (
    <DetailSection title={m.profile_detail_section_file()}>
      <DetailRow
        label={m.profile_detail_edit_content()}
        loading={task.isPending}
        trailing={
          <EditDocumentOutlineRounded
            className="text-on-surface-variant size-5 shrink-0"
            aria-hidden
          />
        }
        onClick={editContent}
      />

      {isDesktop && (
        <DetailRow
          label={m.profile_detail_open_file()}
          trailing={
            <OpenInNewRounded
              className="text-on-surface-variant size-5 shrink-0"
              aria-hidden
            />
          }
          onClick={openFile}
        />
      )}

      {isDesktop && (
        <DetailRow
          label={m.profile_detail_show_in_file_manager()}
          trailing={
            <FolderOpenOutlineRounded
              className="text-on-surface-variant size-5 shrink-0"
              aria-hidden
            />
          }
          onClick={showInFileManager}
        />
      )}
    </DetailSection>
  );
}

import {
  invokeMutation,
  mutations,
  unwrapResult,
  type ProfileItem_Serialize,
} from '@chimera/interface';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

/** Reveals the profile's file in the system file manager. */
export const useShowInFileManager = (profile: ProfileItem_Serialize) =>
  useLockFn(async () => {
    try {
      unwrapResult(await invokeMutation(mutations.viewProfile, [profile.uid]));
    } catch (error) {
      await message(formatError(error), {
        title: m.profile_detail_show_in_file_manager(),
        kind: 'error',
      });
    }
  });

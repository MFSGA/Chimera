import { MutationUnconfirmedError } from '@chimera/interface';
import { Notice } from '@/components/base';
import * as m from '@/paraglide/messages';
import { message } from './notification';

// A dialog failure must not change an already settled profile operation.
export async function profileMessage(
  text: string,
  options: {
    title: string;
    kind: 'error' | 'info' | 'warning';
    error?: unknown;
    modal?: boolean;
  },
) {
  const safeText = text.replace(/https?:\/\/[^\s]+/gi, '[…]');
  try {
    await message(safeText, options);
  } catch {
    if (options.kind === 'error') Notice.error(safeText);
    else Notice.info(safeText);
  }
}

// A lost IPC reply does not establish whether the write committed. Re-read
// the shared profile query without replaying the mutation.
export async function reportProfileError(
  error: unknown,
  text: string,
  refetch: () => Promise<unknown>,
  modal = false,
) {
  if (error instanceof MutationUnconfirmedError) {
    await refetch();
    await profileMessage(m.configuration_unconfirmed(), {
      title: m.profile_error_title(),
      kind: 'warning',
    });
    return;
  }
  await profileMessage(text, {
    title: m.profile_error_title(),
    kind: 'error',
    error,
    modal,
  });
}

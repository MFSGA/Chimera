import { Notice } from '@/components/base';
import { candidateSnapshotId } from '@/utils/ipc-error';
import { message } from '@/utils/notification';

export async function showSubscriptionError(
  text: string,
  title: string,
  error?: unknown,
  modal = false,
) {
  // Backend errors may echo a private subscription URL.
  const safeText = text.replace(/https?:\/\/[^\s]+/gi, '[…]');
  try {
    const candidate = candidateSnapshotId(error);
    await message(safeText, {
      title,
      kind: 'error',
      ...(candidate && { candidate, modal }),
    });
  } catch {
    // A failed native dialog must not reject the click handler.
    Notice.error(safeText);
  }
}

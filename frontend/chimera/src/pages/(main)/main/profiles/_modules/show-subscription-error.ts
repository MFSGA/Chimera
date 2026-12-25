import { Notice } from '@/components/base';
import { message } from '@/utils/notification';

export async function showSubscriptionError(text: string, title: string) {
  // Backend errors may echo a private subscription URL.
  const safeText = text.replace(/https?:\/\/[^\s]+/gi, '[…]');
  try {
    await message(safeText, { title, kind: 'error' });
  } catch {
    // A failed native dialog must not reject the click handler.
    Notice.error(safeText);
  }
}

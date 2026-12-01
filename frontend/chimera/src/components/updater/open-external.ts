import { commands, unwrapResult } from '@chimera/interface';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export async function openExternal(href: string) {
  try {
    const url = new URL(href);
    if (!['http:', 'https:', 'mailto:'].includes(url.protocol)) return;
  } catch {
    return;
  }
  try {
    unwrapResult(await commands.openThat(href));
  } catch (error) {
    await message(formatError(error), {
      kind: 'error',
      title: m.common_error(),
    });
  }
}

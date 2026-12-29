import {
  inspectUpdater,
  type ClashCore,
  type UpdaterSummary,
  type useClashCores,
} from '@chimera/interface';
import { filesize } from 'filesize';
import { useMemo } from 'react';
import { m } from '@/paraglide/messages';

type Download = {
  core: ClashCore;
  api: ReturnType<typeof useClashCores>;
};

// Both presentations own their progress display. Inspect one request at a
// time until the updater finishes replacing the binary and bundled skills.
export const run = async (
  { core, api }: Download,
  setProgress: (result: UpdaterSummary) => void,
) => {
  const updaterId = await api.updateCore.mutateAsync(core);
  if (updaterId == null) throw Error(m.settings_about_update_failed());
  for (;;) {
    const result = await inspectUpdater(updaterId);
    const { state } = result.downloader;
    if (typeof result.state === 'object') throw Error(result.state.failed);
    if (typeof state === 'object') throw Error(state.failed);
    setProgress(result);
    if (result.state === 'done') break;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  await api.refetchVersions();
};

export function useCoreUpdateProgress(
  updater: UpdaterSummary | undefined,
  pending: boolean,
) {
  const progress = useMemo(() => {
    if (!updater || !pending) {
      return 0;
    }

    const { downloaded, total } = updater.downloader;
    if (total <= 0) {
      return 0;
    }

    return Math.min((downloaded / total) * 100, 100);
  }, [updater, pending]);

  const stateLabel = useMemo(() => {
    if (!updater || !pending) {
      return null;
    }

    const state = updater.state;

    if (state === 'downloading') {
      const { downloaded, total, speed } = updater.downloader;
      return `${filesize(downloaded, { standard: 'iec' })} / ${filesize(total, { standard: 'iec' })} · ${filesize(speed ?? 0, { standard: 'iec' })}/s`;
    }

    if (state === 'decompressing') {
      return m.settings_clash_core_manager_card_decompressing();
    }

    if (state === 'replacing') {
      return m.settings_clash_core_manager_card_replacing();
    }

    if (state === 'restarting') {
      return m.settings_clash_core_manager_card_restarting();
    }

    if (state === 'done') {
      return m.settings_clash_core_manager_card_done();
    }

    return null;
  }, [updater, pending]);

  return { progress, stateLabel };
}

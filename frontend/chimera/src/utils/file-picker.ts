import { open } from '@tauri-apps/plugin-dialog';

export type SelectedFile =
  { type: 'path'; path: string } | { type: 'file'; file: File };
export const pickFile = async (
  title: string | null,
  filters: { name: string; extensions: string[] }[],
): Promise<SelectedFile | null> => {
  const selected = await open({
    title: title ?? undefined,
    directory: false,
    multiple: false,
    filters,
  });
  return typeof selected === 'string' ? { type: 'path', path: selected } : null;
};

import type {
  ProfileListingItem_Serialize,
  ProfilesListing_Serialize,
} from '@chimera/interface';

export function listingSource(item: ProfileListingItem_Serialize) {
  return item.type === 'transform'
    ? item.transform.source
    : item.config.type === 'file'
      ? item.config.source
      : undefined;
}
export function listingGroups(listing: ProfilesListing_Serialize) {
  const byId = new Map(listing.items.map((item) => [item.uid, item]));
  const seen = new Set<string>();
  const folders = listing.folders.map((folder) => ({
    id: folder.id,
    name: folder.name,
    items: folder.members.flatMap((uid) => {
      const item = byId.get(uid);
      if (!item || item.type !== 'config' || seen.has(uid)) return [];
      seen.add(uid);
      return [item];
    }),
  }));
  return {
    folders,
    ungrouped: listing.items.filter(
      (item) => item.type === 'config' && !seen.has(item.uid),
    ),
    transforms: listing.items.filter((item) => item.type === 'transform'),
  };
}
export function validImportUrl(value: string) {
  try {
    const url = new URL(value.trim());
    return ['http:', 'https:'].includes(url.protocol) && !!url.hostname;
  } catch {
    return false;
  }
}
/** Never infer raw file access from profile write permission. */
export function profileActions(
  item: ProfileListingItem_Serialize,
  canCall: (name: string) => boolean,
) {
  const source = listingSource(item);
  return {
    activate: item.type === 'config' && canCall('activate_profile'),
    update: source?.type === 'remote' && canCall('update_profile'),
    read: !!source && canCall('read_profile_file'),
    edit:
      !!source && canCall('read_profile_file') && canCall('save_profile_file'),
    rename: canCall('patch_profile_metadata'),
    remove: canCall('delete_profile'),
  };
}

import assert from 'node:assert/strict';
import type {
  ProfileListingItem_Serialize,
  ProfilesListing_Serialize,
} from '@chimera/interface';
import { test } from 'vitest';
import {
  listingGroups,
  listingSource,
  profileActions,
  validImportUrl,
} from '../src/browser/profile-model';

const remote: ProfileListingItem_Serialize = {
  uid: 'remote',
  name: 'Remote',
  custom_name: true,
  has_desc: true,
  type: 'config',
  config: {
    type: 'file',
    source: {
      type: 'remote',
      option: {
        has_user_agent: true,
        with_proxy: false,
        self_proxy: false,
        update_interval_minutes: 30,
      },
      subscription: { upload: 1, download: 2, total: 10 },
    },
    transforms: [],
  },
};
const composite: ProfileListingItem_Serialize = {
  uid: 'combo',
  name: 'Composite',
  custom_name: true,
  has_desc: false,
  type: 'config',
  config: { type: 'composition', base: 'remote' },
};
const transform: ProfileListingItem_Serialize = {
  uid: 'overlay',
  name: 'Overlay',
  custom_name: true,
  has_desc: false,
  type: 'transform',
  transform: {
    type: 'overlay',
    source: { type: 'local', binding: { type: 'managed' } },
  },
};
const listing: ProfilesListing_Serialize = {
  current: 'remote',
  global_transforms: ['overlay'],
  folders: [
    {
      id: 'folder',
      name: 'Folder',
      members: ['remote', 'overlay', 'missing', 'remote'],
    },
  ],
  proxy_group_layouts: {},
  items: [remote, composite, transform],
};
const permits =
  (...names: string[]) =>
  (name: string) =>
    names.includes(name);
test('listing preserves folder order and never duplicates config or misclassifies transforms', () => {
  const groups = listingGroups(listing);
  assert.deepEqual(
    groups.folders[0].items.map((item) => item.uid),
    ['remote'],
  );
  assert.deepEqual(
    groups.ungrouped.map((item) => item.uid),
    ['combo'],
  );
  assert.deepEqual(
    groups.transforms.map((item) => item.uid),
    ['overlay'],
  );
  assert.equal(listingSource(composite), undefined);
});
test('viewer never receives write or sensitive raw-file actions', () => {
  assert.deepEqual(profileActions(remote, permits('get_profiles_listing')), {
    activate: false,
    update: false,
    read: false,
    edit: false,
    rename: false,
    remove: false,
  });
  assert.equal(
    profileActions(remote, permits('save_profile_file')).edit,
    false,
  );
  assert.equal(
    profileActions(remote, permits('read_profile_file')).edit,
    false,
  );
  assert.equal(
    profileActions(remote, permits('read_profile_file', 'save_profile_file'))
      .edit,
    true,
  );
});
test('composition has no raw file and transforms cannot activate', () => {
  const all = () => true;
  assert.equal(profileActions(composite, all).read, false);
  assert.equal(profileActions(composite, all).update, false);
  assert.equal(profileActions(transform, all).activate, false);
  assert.equal(profileActions(transform, all).update, false);
  assert.equal(profileActions(remote, all).update, true);
});
test('remote import accepts HTTP(S) only, never a local file or script scheme', () => {
  for (const url of ['https://example.test/sub', 'http://example.test/']) {
    assert.equal(validImportUrl(url), true);
  }
  for (const url of [
    'file:///etc/passwd',
    'javascript:alert(1)',
    'data:text/plain,x',
    'not a URL',
    '',
  ]) {
    assert.equal(validImportUrl(url), false);
  }
});

import {
  getProfileSource,
  isConfigItem,
  isTransformItem,
  useProfile,
  type ProfileItem_Serialize,
} from '@chimera/interface';
import { nanoid } from 'nanoid';
import { useEffect, useMemo, useRef, useState } from 'react';

type CurrentProfileData = ProfileItem_Serialize & {
  language: string;
  extension: string;
  readOnly: boolean;
  virtualPath: string;
  schemaType?: 'clash' | 'merge';
};

export function useCurrentProfile(uid: string): {
  data: CurrentProfileData | undefined;
} & Omit<ReturnType<typeof useProfile>['query'], 'data'> {
  const profiles = useProfile();

  // The model path must stay stable across profiles refetches: a new path
  // makes @monaco-editor/react create a fresh model from the saved content and
  // swap it in, dropping the user's unsaved edits from the screen.
  const [modelId] = useState(() => nanoid());

  const currentProfile = useMemo(() => {
    const item = profiles.query.data?.items?.find((item) => item.uid === uid);

    if (item) {
      let language = 'yaml';
      let extension = 'yaml';
      // A remote source is overwritten by the next refresh.
      const readOnly = getProfileSource(item)?.type === 'remote';
      let schemaType: CurrentProfileData['schemaType'];

      if (isConfigItem(item)) {
        schemaType = 'clash';
      } else if (isTransformItem(item)) {
        if (item.transform.type === 'overlay') {
          schemaType = 'merge';
        } else if (item.transform.type === 'script') {
          if (item.transform.runtime === 'javascript') {
            language = 'javascript';
            extension = 'js';
          } else if (item.transform.runtime === 'lua') {
            language = 'lua';
            extension = 'lua';
          }
        }
      }

      return {
        ...item,
        language,
        extension,
        readOnly,
        schemaType,
        virtualPath: `${modelId}${schemaType ? `.${schemaType}` : ''}.${language}`,
      };
    }
  }, [profiles.query.data, uid, modelId]);

  return {
    ...profiles.query,
    data: currentProfile,
  };
}

/**
 * The editor's draft of `saved`. It follows the saved content, which another
 * window or a sync can change, until the user edits it.
 */
export function useDraft(saved: string | undefined) {
  const [draft, setDraft] = useState<string>();
  // The content last shown, which an untouched draft still equals.
  const shown = useRef<string>(undefined);

  useEffect(() => {
    if (saved === undefined) return;
    const previous = shown.current;
    shown.current = saved;
    setDraft((draft) =>
      draft === undefined || draft === previous ? saved : draft,
    );
  }, [saved]);

  return [draft, setDraft] as const;
}

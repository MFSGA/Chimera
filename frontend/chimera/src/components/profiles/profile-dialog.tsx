import {
  getRemoteSource,
  ProfileTemplate,
  remoteProfileDefinitionOf,
  useProfile,
  useProfileContent,
  type NewProfileRequest_Deserialize,
  type ProfileQueryResultItem,
} from '@chimera/interface';
import { BaseDialog } from '@chimera/ui';
import { Divider, InputAdornment, MenuItem, TextField } from '@mui/material';
import { useAsyncEffect, useLatest } from 'ahooks';
import { type editor } from 'monaco-editor';
import {
  createContext,
  lazy,
  Suspense,
  use,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { Controller, useForm } from 'react-hook-form';
import { subscriptionUrlSchema } from '@/pages/(main)/main/profiles/_modules/subscription-url-schema';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { ReadProfile } from './read-profile';

const ProfileMonacoViewer = lazy(() => import('./profile-monaco-viewer'));

type ProfileDialogForm = {
  type: 'remote' | 'local';
  name: string;
  desc: string;
  url: string;
  option: {
    user_agent: string | null;
    with_proxy: boolean | null;
    self_proxy: boolean | null;
    update_interval_minutes: number | null;
  };
};

export interface ProfileDialogProps {
  profile?: ProfileQueryResultItem;
  open: boolean;
  onClose: () => void;
}

export type AddProfileContextValue = {
  type?: 'remote' | 'local';
  name: string | null;
  desc: string | null;
  url: string;
  /** Destination folder for newly created Config profiles. */
  folder?: import('@chimera/interface').FolderId | null;
};

export const AddProfileContext = createContext<AddProfileContextValue | null>(
  null,
);

export const ProfileDialog = ({
  profile,
  open,
  onClose,
}: ProfileDialogProps) => {
  const { create, patchMetadata, patchRemoteOptions, replaceDefinition } =
    useProfile();

  const contentFn = useProfileContent(profile?.uid ?? '');
  const remoteSource = profile ? getRemoteSource(profile) : undefined;

  const localProfile = useRef('');
  const addProfileCtx = use(AddProfileContext);
  const [isEdit, setIsEdit] = useState(!!profile);
  const [localProfileMessage] = useState('');

  const { control, watch, handleSubmit, reset, setValue } =
    useForm<ProfileDialogForm>({
      defaultValues: {
        type: addProfileCtx?.type ?? (remoteSource ? 'remote' : 'local'),
        name:
          profile?.name ??
          addProfileCtx?.name ??
          m.profile_new_profile_default_name(),
        desc: profile?.desc ?? addProfileCtx?.desc ?? '',
        url: remoteSource?.url ?? addProfileCtx?.url ?? '',
        option: {
          user_agent: remoteSource?.option.user_agent ?? null,
          with_proxy: remoteSource?.option.with_proxy ?? null,
          self_proxy: remoteSource?.option.self_proxy ?? null,
          update_interval_minutes:
            remoteSource?.option.update_interval_minutes ?? null,
        },
      },
    });

  useEffect(() => {
    if (addProfileCtx) {
      if (addProfileCtx.type) setValue('type', addProfileCtx.type);
      setValue('url', addProfileCtx.url);
      if (addProfileCtx.desc) setValue('desc', addProfileCtx.desc);
      if (addProfileCtx.name) setValue('name', addProfileCtx.name);
    }
  }, [addProfileCtx, setValue]);

  const isRemote = watch('type') === 'remote';

  useEffect(() => {
    setIsEdit(!!profile);
  }, [profile]);

  const commonProps = useMemo(
    () => ({
      autoComplete: 'off',
      autoCorrect: 'off',
      fullWidth: true,
    }),
    [],
  );

  const handleProfileSelected = (content: string) => {
    localProfile.current = content;
  };

  const [editor, setEditor] = useState({
    value: '',
    language: 'yaml',
  });

  const latestEditor = useLatest(editor);

  const editorMarks = useRef<editor.IMarker[]>([]);

  const editorHasError = () =>
    editorMarks.current.length > 0 &&
    editorMarks.current.some((m) => m.severity === 8);

  const onSubmit = handleSubmit(async (form) => {
    if (editorHasError()) {
      message(m.profile_error_before_save(), {
        kind: 'error',
      });
      return;
    }

    const toCreate = async () => {
      if (isRemote) {
        const data = form;

        await create.mutateAsync({
          type: 'url',
          data: {
            url: data.url ?? '',
            folder: addProfileCtx?.folder ?? null,
            option: data.option
              ? {
                  ...data.option,
                  user_agent: data.option.user_agent ?? null,
                }
              : null,
          },
        });
      } else {
        const request: NewProfileRequest_Deserialize = {
          metadata: { name: form.name, desc: form.desc || null },
          folder: addProfileCtx?.folder ?? null,
          definition: {
            type: 'config',
            config: {
              type: 'file',
              source: {
                type: 'local',
                binding: { type: 'managed', file: 'pending.yaml' },
              },
              transforms: [],
            },
          },
        };
        await create.mutateAsync({
          type: 'manual',
          data: {
            request,
            fileData: localProfile.current || ProfileTemplate.profile,
          },
        });
      }
    };

    const toUpdate = async () => {
      const value = latestEditor.current.value;
      const uid = profile?.uid;

      if (!uid) {
        return;
      }

      // Remote profile files are materialized by subscription refresh and are
      // read-only; edit their metadata and sync options without saving content.
      if (!remoteSource) await contentFn.upsert.mutateAsync(value);

      await patchMetadata.mutateAsync({
        uid,
        patch: { name: form.name, desc: form.desc || null },
      });
      if (remoteSource) {
        await patchRemoteOptions.mutateAsync({
          uid,
          patch: {
            user_agent: form.option.user_agent,
            with_proxy: form.option.with_proxy,
            self_proxy: form.option.self_proxy,
            update_interval_minutes: form.option.update_interval_minutes,
          },
        });
        const definition = profile ? remoteProfileDefinitionOf(profile) : null;
        if (
          definition?.type === 'config' &&
          definition.config.type === 'file' &&
          definition.config.source.type === 'remote'
        ) {
          await replaceDefinition.mutateAsync({
            uid,
            definition: {
              ...definition,
              config: {
                ...definition.config,
                source: { ...definition.config.source, url: form.url },
              },
            },
          });
        }
      }
    };

    try {
      if (isEdit) {
        await toUpdate();
      } else {
        await toCreate();
      }

      setTimeout(() => reset(), 300);

      onClose();
    } catch (err) {
      message(m.profile_error_save_failed() + ' \n' + formatError(err), {
        kind: 'error',
        error: err,
        modal: true,
      });
    }
  });

  const dialogProps = isEdit && {
    contentStyle: {
      overflow: 'hidden',
      padding: 0,
    },
    full: true,
  };

  const MetaInfo = useMemo(
    () => (
      <div className="flex flex-col gap-4 pt-2 pb-2">
        {!isEdit && (
          <Controller
            name="type"
            control={control}
            rules={{ required: 'This field is required' }}
            render={({ field, fieldState }) => (
              <TextField
                {...commonProps}
                select
                size="small"
                required
                label={m.profile_type_label()}
                name={field.name}
                value={field.value ?? ''}
                onChange={field.onChange}
                onBlur={field.onBlur}
                inputRef={field.ref}
                error={!!fieldState.error}
                helperText={fieldState.error?.message}
              >
                <MenuItem value="remote">{m.profile_remote_label()}</MenuItem>
                <MenuItem value="local">{m.profile_local_label()}</MenuItem>
              </TextField>
            )}
          />
        )}

        <Controller
          name="name"
          control={control}
          rules={{ required: 'This field is required' }}
          render={({ field, fieldState }) => (
            <TextField
              size="small"
              fullWidth
              required
              label={m.profile_form_name_label()}
              name={field.name}
              value={field.value ?? ''}
              onChange={field.onChange}
              onBlur={field.onBlur}
              inputRef={field.ref}
              error={!!fieldState.error}
              helperText={fieldState.error?.message}
            />
          )}
        />

        <Controller
          name="desc"
          control={control}
          render={({ field, fieldState }) => (
            <TextField
              {...commonProps}
              size="small"
              multiline
              label={m.profile_form_desc_label()}
              name={field.name}
              value={field.value ?? ''}
              onChange={field.onChange}
              onBlur={field.onBlur}
              inputRef={field.ref}
              error={!!fieldState.error}
              helperText={fieldState.error?.message}
            />
          )}
        />

        {isRemote && (
          <>
            <Controller
              name="url"
              control={control}
              rules={{
                required: 'This field is required',
                validate: (value) =>
                  subscriptionUrlSchema.safeParse(value).success ||
                  m.subscription_onboarding_invalid_protocol(),
              }}
              render={({ field, fieldState }) => (
                <TextField
                  {...commonProps}
                  size="small"
                  multiline
                  required
                  label={m.profile_subscription_url_label()}
                  name={field.name}
                  value={field.value ?? ''}
                  onChange={field.onChange}
                  onBlur={field.onBlur}
                  inputRef={field.ref}
                  error={!!fieldState.error}
                  helperText={fieldState.error?.message}
                />
              )}
            />

            <Controller
              name="option.user_agent"
              control={control}
              render={({ field, fieldState }) => (
                <TextField
                  {...commonProps}
                  size="small"
                  label={m.profile_user_agent_label()}
                  name={field.name}
                  value={field.value ?? ''}
                  onChange={field.onChange}
                  onBlur={field.onBlur}
                  inputRef={field.ref}
                  error={!!fieldState.error}
                  helperText={fieldState.error?.message}
                  placeholder="clash-chimera/vdemo"
                />
              )}
            />

            <Controller
              name="option.update_interval_minutes"
              control={control}
              render={({ field, fieldState }) => (
                <TextField
                  data-slot="legacy-profile-update-interval"
                  {...commonProps}
                  size="small"
                  type="number"
                  label={m.profile_update_interval_label()}
                  name={field.name}
                  value={field.value ?? ''}
                  onChange={(event) => {
                    const value = event.target.value;
                    field.onChange(value === '' ? null : Number(value));
                  }}
                  onBlur={field.onBlur}
                  inputRef={field.ref}
                  error={!!fieldState.error}
                  helperText={
                    fieldState.error?.message ??
                    m.profile_update_option_disabled_hint()
                  }
                  slotProps={{
                    htmlInput: { min: 0 },
                    input: {
                      endAdornment: (
                        <InputAdornment position="end">
                          {m.profile_minutes_unit()}
                        </InputAdornment>
                      ),
                    },
                  }}
                />
              )}
            />
          </>
        )}

        {!isRemote && !isEdit && (
          <>
            <ReadProfile
              key="read_profile"
              onSelected={handleProfileSelected}
            />

            {localProfileMessage && (
              <div className="ml-2 text-red-500">{localProfileMessage}</div>
            )}
            <span className="px-2 text-xs">* {m.profile_upload_hint()}</span>
          </>
        )}
      </div>
    ),
    [commonProps, control, isEdit, isRemote, localProfileMessage],
  );

  useAsyncEffect(async () => {
    if (profile) {
      const source = getRemoteSource(profile);
      reset({
        type: source ? 'remote' : 'local',
        name: profile.name,
        desc: profile.desc ?? '',
        url: source?.url ?? '',
        option: {
          user_agent: source?.option.user_agent ?? null,
          with_proxy: source?.option.with_proxy ?? null,
          self_proxy: source?.option.self_proxy ?? null,
          update_interval_minutes:
            source?.option.update_interval_minutes ?? null,
        },
      });
    }

    if (isEdit) {
      try {
        const value = contentFn.query.data ?? '';
        setEditor((editor) => ({ ...editor, value }));
      } catch (error) {
        console.error(error);
      }
    }
  }, [open]);

  return (
    <BaseDialog
      title={isEdit ? m.profile_update_option_edit() : m.profile_create_title()}
      open={open}
      onClose={() => onClose()}
      closeTestId="profile-dialog-close"
      onOk={onSubmit}
      divider
      {...dialogProps}
    >
      {isEdit ? (
        <div className="flex h-full">
          <div className="min-w-72 overflow-auto p-4">{MetaInfo}</div>

          <Divider orientation="vertical" />

          <Suspense fallback={null}>
            {open && (
              <ProfileMonacoViewer
                className="w-full"
                readonly={isRemote}
                schemaType="clash"
                value={editor.value}
                onChange={(value) =>
                  setEditor((editor) => ({ ...editor, value }))
                }
                onValidate={(marks) => (editorMarks.current = marks)}
                language={editor.language}
              />
            )}
          </Suspense>
        </div>
      ) : (
        MetaInfo
      )}
    </BaseDialog>
  );
};

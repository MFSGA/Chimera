import {
  useProfile,
  type FolderId,
  type NewProfileRequest_Deserialize,
  type ProfileSource_Deserialize,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent, CardFooter, CardHeader } from '@chimera/ui/card';
import {
  ModalClose,
  ModalContent,
  ModalTitle,
  useModal,
} from '@chimera/ui/modal';
import { ScrollArea } from '@chimera/ui/scroll-area';
import {
  SegmentedButton,
  SegmentedButtonItem,
} from '@chimera/ui/segmented-button';
import { zodResolver } from '@hookform/resolvers/zod';
import { useEffect, useState } from 'react';
import { FormProvider, useForm, useWatch } from 'react-hook-form';
import { useImportUrl } from '@/components/profile-import/import-url-provider';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  CompositionMembersField,
  ExternalFileField,
  LocalFileField,
  MetadataFields,
  RemoteFields,
} from './create-profile-fields';
import {
  CONFIG_KINDS,
  definitionOf,
  fallbackName,
  formSchema,
  getDefaultValues,
  KIND_LABELS,
  templateOf,
  TRANSFORM_KINDS,
  type CreateKind,
  type CreateSource,
  type FormValues,
} from './create-profile-schema';

const SOURCE_LABELS = {
  remote: () => m.profile_source_remote(),
  local: () => m.profile_source_local(),
  external: () => m.profile_source_external(),
} satisfies Record<CreateSource, () => string>;

// Materialization rewrites the managed path to `{uid}.{ext}` on add.
const PENDING_FILE = 'pending.yaml';

export default function CreateProfileModal({
  kind,
  folder,
  source,
  initialValues,
}: {
  /** Initial kind; also decides whether config or transform kinds are offered. */
  kind: CreateKind;
  /** Folder a created Config joins; transforms are never foldered. */
  folder?: FolderId | null;
  source: CreateSource;
  initialValues?: Partial<Pick<FormValues, 'name' | 'desc' | 'url'>>;
}) {
  const { open, setOpen } = useModal();

  const { create, patchMetadata } = useProfile();
  const importUrl = useImportUrl();
  const [fileLoading, setFileLoading] = useState(false);

  const isConfig = (CONFIG_KINDS as readonly CreateKind[]).includes(kind);

  const form = useForm<FormValues>({
    resolver: zodResolver(formSchema),
    defaultValues: getDefaultValues(kind, source),
  });

  useEffect(() => {
    if (open) {
      form.reset({ ...getDefaultValues(kind, source), ...initialValues });
      setFileLoading(false);
    }
  }, [open, kind, source, form, initialValues]);

  const currentKind = useWatch({ control: form.control, name: 'kind' });
  const currentSource = useWatch({ control: form.control, name: 'source' });

  const folderOf = (valueKind: CreateKind) =>
    (CONFIG_KINDS as readonly CreateKind[]).includes(valueKind)
      ? (folder ?? null)
      : null;

  /** The import dialog decides the kind; resolves false when cancelled. */
  const createRemote = async (values: FormValues) => {
    const uid = await importUrl({
      url: values.url,
      name: values.name.trim() || null,
      option: {
        user_agent: values.option.user_agent || null,
        with_proxy: values.option.with_proxy,
        self_proxy: values.option.self_proxy,
        update_interval_minutes: values.option.update_interval,
      },
      folder: folder ?? null,
    });
    if (uid === null) return false;

    // The profile exists once import returns, so a failed desc patch must not
    // be reported as a create failure (retrying would import a duplicate).
    if (values.desc) {
      try {
        await patchMetadata.mutateAsync({
          uid,
          patch: { name: null, desc: values.desc },
        });
      } catch (error) {
        message(
          m.profile_import_rename_failed_message({
            error: formatError(error),
          }),
          { title: m.common_error(), kind: 'warning' },
        );
      }
    }
    return true;
  };

  const createManual = async (values: FormValues) => {
    const metadata = { name: fallbackName(values), desc: values.desc || null };

    let request: NewProfileRequest_Deserialize;
    let fileData: string | null = null;

    if (values.kind === 'composition') {
      request = {
        metadata,
        definition: {
          type: 'config',
          config: {
            type: 'composition',
            base: null,
            extend_proxies_from: values.members,
            transforms: [],
          },
        },
        folder: folderOf(values.kind),
      };
    } else {
      const profileSource: ProfileSource_Deserialize =
        values.source === 'external'
          ? {
              type: 'local',
              binding: {
                type: 'external',
                file: PENDING_FILE,
                target: values.externalPath,
                mode: values.externalMode,
              },
            }
          : {
              type: 'local',
              binding: { type: 'managed', file: PENDING_FILE },
            };

      request = {
        metadata,
        definition: definitionOf(values.kind, profileSource),
        folder: folderOf(values.kind),
      };

      if (values.source === 'local') {
        fileData = values.fileContent ?? templateOf(values.kind);
      }
    }

    await create.mutateAsync({ type: 'manual', data: { request, fileData } });
  };

  const blockTask = useBlockTask(
    'create-profile',
    form.handleSubmit(async (values) => {
      if (fileLoading) return;
      try {
        if (values.kind !== 'composition' && values.source === 'remote') {
          if (!(await createRemote(values))) {
            return;
          }
        } else {
          await createManual(values);
        }

        setOpen(false);
      } catch (error) {
        message(
          m.profile_create_failed_message({ error: formatError(error) }),
          { title: m.common_error(), kind: 'error' },
        );
      }
    }),
  );

  const handleSubmit = useLockFn(blockTask.execute);

  const kinds = isConfig ? CONFIG_KINDS : TRANSFORM_KINDS;

  return (
    <ModalContent dismissible={!blockTask.isPending && !fileLoading}>
      <Card
        className="w-96 max-w-[calc(100vw-2rem)]"
        data-slot="create-profile-modal"
      >
        <CardHeader>
          <ModalTitle>
            {isConfig
              ? m.profile_create_config_title()
              : m.profile_create_transform_title()}
          </ModalTitle>
        </CardHeader>

        <CardContent asChild>
          <ScrollArea className="max-h-[80dvh]">
            <FormProvider {...form}>
              <fieldset
                disabled={blockTask.isPending || fileLoading}
                className="space-y-4 pt-2"
              >
                {/* A remote kind is confirmed after the download. */}
                {(currentSource !== 'remote' ||
                  currentKind === 'composition') && (
                  <SegmentedButton
                    size="sm"
                    value={currentKind}
                    onValueChange={(value) => {
                      if (value) {
                        if (fileLoading || blockTask.isPending) return;
                        form.setValue('kind', value as CreateKind);
                        // accepted file types follow the kind
                        form.setValue('fileName', null);
                        form.setValue('fileContent', null);
                        form.setValue('externalPath', '');
                      }
                    }}
                  >
                    {kinds.map((item) => (
                      <SegmentedButtonItem key={item} value={item}>
                        {KIND_LABELS[item]()}
                      </SegmentedButtonItem>
                    ))}
                  </SegmentedButton>
                )}

                {currentKind !== 'composition' && (
                  <SegmentedButton
                    size="sm"
                    value={currentSource}
                    onValueChange={(value) => {
                      if (value) {
                        if (fileLoading || blockTask.isPending) return;
                        form.setValue('source', value as CreateSource);
                        form.clearErrors();
                      }
                    }}
                  >
                    {(['remote', 'local', 'external'] as const).map((item) => (
                      <SegmentedButtonItem key={item} value={item}>
                        {SOURCE_LABELS[item]()}
                      </SegmentedButtonItem>
                    ))}
                  </SegmentedButton>
                )}

                <MetadataFields />

                {currentKind === 'composition' ? (
                  <CompositionMembersField />
                ) : currentSource === 'remote' ? (
                  <RemoteFields />
                ) : currentSource === 'local' ? (
                  <LocalFileField
                    key={currentKind}
                    disabled={blockTask.isPending || fileLoading}
                    onLoadingChange={setFileLoading}
                  />
                ) : (
                  <ExternalFileField
                    disabled={blockTask.isPending || fileLoading}
                    onLoadingChange={setFileLoading}
                  />
                )}
              </fieldset>
            </FormProvider>
          </ScrollArea>
        </CardContent>

        <CardFooter className="gap-1">
          <Button
            onClick={handleSubmit}
            loading={blockTask.isPending}
            disabled={blockTask.isPending || fileLoading}
            data-slot="create-profile-submit"
          >
            {m.common_submit()}
          </Button>

          <ModalClose
            disabled={blockTask.isPending || fileLoading}
            data-slot="create-profile-cancel"
          >
            {m.common_cancel()}
          </ModalClose>
        </CardFooter>
      </Card>
    </ModalContent>
  );
}

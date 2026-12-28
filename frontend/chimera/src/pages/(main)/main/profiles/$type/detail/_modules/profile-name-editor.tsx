import { useProfile, type ProfileQueryResultItem } from '@chimera/interface';
import { Input } from '@chimera/ui/input';
import { Modal, ModalTrigger, useModal } from '@chimera/ui/modal';
import { zodResolver } from '@hookform/resolvers/zod';
import { AnimatePresence } from 'motion/react';
import { ComponentProps } from 'react';
import { Controller, useForm } from 'react-hook-form';
import { z } from 'zod';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { reportProfileError } from '@/utils/profile-message';
import AnimatedErrorItem from '../../../_modules/error-item';
import ProfileFieldDialog from './profile-field-dialog';

const formSchema = z.object({
  name: z
    .string()
    .trim()
    .min(1, { message: m.profile_create_config_name_required() }),
});

export default function ProfileNameEditor(
  props: ComponentProps<typeof ProfileNameEditorForm>,
) {
  return (
    <Modal>
      <ProfileNameEditorForm {...props} />
    </Modal>
  );
}

function ProfileNameEditorForm({
  profile,
  ...props
}: ComponentProps<typeof ModalTrigger> & {
  profile: ProfileQueryResultItem;
}) {
  const { query, patchMetadata } = useProfile();

  const { setOpen } = useModal();

  const form = useForm<z.infer<typeof formSchema>>({
    resolver: zodResolver(formSchema),
    defaultValues: {
      name: profile.name,
    },
  });

  const blockTask = useBlockTask(
    `update-profile-name-${profile.uid}`,
    (name: string) =>
      patchMetadata.mutateAsync({ uid: profile.uid, patch: { name } }),
  );

  const handleSubmit = useLockFn(
    form.handleSubmit(async ({ name }) => {
      try {
        await blockTask.execute(name);
      } catch (error) {
        await reportProfileError(
          error,
          `${m.profile_update_failed()}\n${formatError(error)}`,
          query.refetch,
          true,
        );
        return;
      }
      setOpen(false);
    }),
  );

  return (
    <ProfileFieldDialog
      {...props}
      title={m.profile_name_editor_title()}
      onOpen={() => form.reset({ name: profile.name })}
      onSave={handleSubmit}
      saving={blockTask.isPending}
      field={
        <Controller
          control={form.control}
          name="name"
          render={({ field }) => (
            <div className="space-y-2">
              <Input
                label={m.profile_name_label()}
                aria-invalid={Boolean(form.formState.errors.name)}
                variant="outlined"
                disabled={blockTask.isPending}
                {...field}
              />

              <AnimatePresence>
                {form.formState.errors.name && (
                  <AnimatedErrorItem className="text-error">
                    {form.formState.errors.name?.message}
                  </AnimatedErrorItem>
                )}
              </AnimatePresence>
            </div>
          )}
        />
      }
    />
  );
}

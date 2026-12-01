import {
  getRemoteSource,
  useProfile,
  type ProfileDefinition_Deserialize,
  type ProfileQueryResultItem,
} from '@chimera/interface';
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
import { message } from '@/utils/notification';
import AnimatedErrorItem from '../../../_modules/error-item';
import { subscriptionUrlSchema } from '../../../_modules/subscription-url-schema';
import ProfileFieldDialog from './profile-field-dialog';

const formSchema = z.object({
  url: subscriptionUrlSchema,
});

/** The definition with its remote source pointed at `url`. */
const withRemoteUrl = (
  profile: ProfileQueryResultItem,
  url: string,
): ProfileDefinition_Deserialize | undefined => {
  const remote = getRemoteSource(profile);
  if (!remote) return undefined;
  const source = { ...remote, url };
  if (profile.type === 'transform') {
    return { type: 'transform', transform: { ...profile.transform, source } };
  }
  if (profile.config.type !== 'file') return undefined;
  return { type: 'config', config: { ...profile.config, source } };
};

export default function SubscriptionUrlEditor(
  props: ComponentProps<typeof SubscriptionUrlEditorForm>,
) {
  return (
    <Modal>
      <SubscriptionUrlEditorForm {...props} />
    </Modal>
  );
}

function SubscriptionUrlEditorForm({
  profile,
  ...props
}: ComponentProps<typeof ModalTrigger> & {
  profile: ProfileQueryResultItem;
}) {
  const { replaceDefinition, update } = useProfile();

  const { setOpen } = useModal();

  const currentUrl = getRemoteSource(profile)?.url ?? '';

  const form = useForm<z.infer<typeof formSchema>>({
    resolver: zodResolver(formSchema),
    defaultValues: {
      url: currentUrl,
    },
  });

  const blockTask = useBlockTask(
    `update-remote-profile-url-${profile.uid}`,
    form.handleSubmit(
      async ({ url }) => {
        try {
          const definition = withRemoteUrl(profile, url);
          if (definition) {
            await replaceDefinition.mutateAsync({
              uid: profile.uid,
              definition,
            });
            // The materialized file still holds the old subscription until a
            // refresh; re-download from the new url immediately so the active
            // rebuild does not keep serving stale content.
            await update.mutateAsync({ uid: profile.uid, option: null });
          }

          setOpen(false);
        } catch (error) {
          message(m.profile_update_failed({ error: formatError(error) }), {
            title: m.profile_error_title(),
            kind: 'error',
          });
        }
      },
      (error) => {
        console.error(error);
        message(formatError(error.url?.message ?? ''), {
          title: m.profile_error_title(),
          kind: 'error',
        });
      },
    ),
  );

  const handleSubmit = useLockFn(blockTask.execute);

  return (
    <ProfileFieldDialog
      {...props}
      title={m.profile_subscription_url_editor_label()}
      onOpen={() => form.reset({ url: currentUrl })}
      onSave={handleSubmit}
      saving={blockTask.isPending}
      field={
        <Controller
          control={form.control}
          name="url"
          render={({ field }) => (
            <div className="space-y-2">
              <Input
                label={m.profile_subscription_url_label()}
                variant="outlined"
                aria-invalid={Boolean(form.formState.errors.url)}
                disabled={blockTask.isPending}
                {...field}
              />

              <AnimatePresence>
                {form.formState.errors.url && (
                  <AnimatedErrorItem className="text-error">
                    {form.formState.errors.url?.message}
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

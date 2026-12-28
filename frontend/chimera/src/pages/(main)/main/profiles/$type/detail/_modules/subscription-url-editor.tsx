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
import AnimatedErrorItem from '../../../_modules/error-item';
import { showSubscriptionError } from '../../../_modules/show-subscription-error';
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
    (save: () => Promise<void>) => save(),
  );

  const handleSubmit = useLockFn(
    form.handleSubmit(
      async ({ url }) => {
        const definition = withRemoteUrl(profile, url);
        if (!definition) return;

        // A refresh can fail after the new definition has already committed.
        // On retry, use the latest profile and avoid writing it a second time.
        let saved = url === currentUrl;
        try {
          await blockTask.execute(async () => {
            if (!saved) {
              await replaceDefinition.mutateAsync({
                uid: profile.uid,
                definition,
              });
              saved = true;
            }
            await update.mutateAsync({ uid: profile.uid, option: null });
          });
          setOpen(false);
        } catch (error) {
          await showSubscriptionError(
            [
              saved
                ? m.profile_subscription_url_saved_refresh_unconfirmed()
                : m.profile_update_failed(),
              formatError(error),
            ].join('\n'),
            m.profile_error_title(),
            error,
            true,
          );
        }
      },
      (error) =>
        showSubscriptionError(
          formatError(error.url?.message ?? ''),
          m.profile_error_title(),
        ),
    ),
  );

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

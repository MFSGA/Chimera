import { type FolderId } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { cn } from '@chimera/utils';
import { zodResolver } from '@hookform/resolvers/zod';
import CloseSmallOutlineRounded from '~icons/material-symbols/close-small-outline-rounded';
import DownloadRounded from '~icons/material-symbols/download-rounded';
import LinkRounded from '~icons/material-symbols/link-rounded';
import { useState } from 'react';
import { Controller, useForm } from 'react-hook-form';
import { z } from 'zod';
import { useImportUrl } from '@/components/profile-import/import-url-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { subscriptionUrlSchema } from './subscription-url-schema';

const formSchema = z.object({
  url: z.string().trim().pipe(subscriptionUrlSchema),
});

export default function ProfileQuickImport({
  folder,
}: {
  /** Folder the imported Config joins; omitted imports it ungrouped. */
  folder?: FolderId | null;
}) {
  const importUrl = useImportUrl();

  const form = useForm<z.infer<typeof formSchema>>({
    resolver: zodResolver(formSchema),
    defaultValues: {
      url: '',
    },
  });

  const handleClear = () => {
    form.reset({ url: '' });
  };

  const hasValue = form.watch('url');

  const [loading, setLoading] = useState(false);

  const handleSubmit = form.handleSubmit(
    async (data) => {
      try {
        setLoading(true);

        const uid = await importUrl({
          url: data.url,
          name: null,
          option: null,
          folder: folder ?? null,
        });
        if (uid === null) return;

        handleClear();

        message(m.profile_quick_import_success_message(), {
          title: m.common_success(),
          kind: 'info',
        });
      } catch (error) {
        void message(formatError(error), {
          title: m.common_error(),
          kind: 'error',
          error,
        });
      } finally {
        setLoading(false);
      }
    },
    (errors) => {
      void message(
        errors.url?.message ?? m.subscription_onboarding_invalid_protocol(),
        {
          title: m.common_error(),
          kind: 'error',
        },
      );
    },
  );

  const submit = useLockFn(async (event: React.FormEvent) => {
    await handleSubmit(event);
  });

  return (
    <form
      noValidate
      className={cn(
        'relative flex min-w-0 flex-1 items-center gap-1',
        'bg-surface h-10 w-full rounded-full pr-1 pl-3',
        'shadow-outline/30 dark:shadow-surface-variant/10 shadow',
      )}
      onSubmit={(event) => {
        event.preventDefault();
        void submit(event);
      }}
      data-slot="profile-quick-import"
    >
      <LinkRounded className="size-6" />

      <Controller
        control={form.control}
        name="url"
        render={({ field }) => (
          <input
            className="h-full min-w-0 flex-1 bg-transparent px-1 text-sm outline-hidden"
            type="url"
            aria-label={m.profile_quick_import_placeholder()}
            readOnly={loading}
            placeholder={m.profile_quick_import_placeholder()}
            autoComplete="off"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            {...field}
          />
        )}
      />

      {hasValue && (
        <>
          {!loading && (
            <Button icon className="size-8" onClick={handleClear} type="button">
              <CloseSmallOutlineRounded className="size-6" />
            </Button>
          )}

          <Button
            icon
            className="size-8"
            type="submit"
            loading={loading}
            disabled={loading}
          >
            <DownloadRounded className="size-6" />
          </Button>
        </>
      )}
    </form>
  );
}

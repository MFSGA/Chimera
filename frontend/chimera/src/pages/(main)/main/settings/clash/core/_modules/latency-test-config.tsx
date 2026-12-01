import { useSetting } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent, CardFooter, CardHeader } from '@chimera/ui/card';
import { Input } from '@chimera/ui/input';
import {
  Modal,
  ModalClose,
  ModalContent,
  ModalTitle,
  ModalTrigger,
  useModal,
} from '@chimera/ui/modal';
import { zodResolver } from '@hookform/resolvers/zod';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
import { AnimatePresence } from 'motion/react';
import { useEffect, useId, type BaseSyntheticEvent } from 'react';
import { Controller, useForm, type UseFormReturn } from 'react-hook-form';
import type { z } from 'zod';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardAnimatedItem,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import {
  DEFAULT_LATENCY_TEST_URL,
  latencyUrlSchema,
} from './latency-test-schema';

type UrlFormValues = z.infer<typeof latencyUrlSchema>;

const reportError = (error: unknown) =>
  message(formatError(error), { title: 'Error', kind: 'error' });

const LatencyUrlForm = ({
  form,
  onSubmit,
}: {
  form: UseFormReturn<UrlFormValues>;
  onSubmit: (event?: BaseSyntheticEvent) => Promise<unknown>;
}) => {
  const id = useId();
  const errorId = `${id}-url-error`;

  return (
    <form
      className="flex flex-col gap-2"
      data-slot="latency-test-url-form"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit(event);
      }}
    >
      <Controller
        name="url"
        control={form.control}
        render={({ field }) => (
          <>
            <Input
              variant="outlined"
              label={m.settings_clash_latency_test_url_label()}
              aria-label={m.settings_clash_latency_test_url_label()}
              value={field.value}
              onChange={(event) => field.onChange(event.target.value)}
              aria-invalid={!!form.formState.errors.url}
              aria-describedby={form.formState.errors.url ? errorId : undefined}
            />

            <ItemLabelDescription className="px-4">
              {m.settings_clash_latency_test_url_description()}
            </ItemLabelDescription>

            <AnimatePresence initial={false}>
              {form.formState.errors.url && (
                <SettingsCardAnimatedItem id={errorId} className="text-error">
                  {form.formState.errors.url.message}
                </SettingsCardAnimatedItem>
              )}
            </AnimatePresence>
          </>
        )}
      />
    </form>
  );
};

export default function LatencyTestConfig() {
  return (
    <Modal>
      <LatencyTestConfigForm />
    </Modal>
  );
}

function LatencyTestConfigForm() {
  const { setOpen } = useModal();

  const latencyUrl = useSetting('default_latency_test');

  const savedUrl = latencyUrl.value ?? '';

  const urlForm = useForm<UrlFormValues>({
    resolver: zodResolver(latencyUrlSchema),
    defaultValues: { url: savedUrl },
  });

  const isDirty = urlForm.formState.isDirty;
  const isSubmitting = urlForm.formState.isSubmitting;

  useEffect(() => {
    if (!urlForm.formState.isDirty) {
      urlForm.reset({ url: savedUrl });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [savedUrl]);

  const submitUrl = useLockFn(
    urlForm.handleSubmit(async (data) => {
      const url = data.url || DEFAULT_LATENCY_TEST_URL;

      try {
        if (url !== savedUrl) {
          await latencyUrl.upsert(url);
        }

        urlForm.reset({ url });

        return true;
      } catch (error) {
        reportError(error);

        return false;
      }
    }),
  );

  const handleReset = () => urlForm.reset({ url: savedUrl });

  const handleApply = useLockFn(async () => {
    if (await submitUrl()) setOpen(false);
  });

  return (
    <SettingsCard data-slot="latency-test-config">
      <>
        <SettingsCardContent asChild>
          <ModalTrigger
            asChild
            onClick={handleReset}
            disabled={latencyUrl.value === undefined || latencyUrl.isPending}
          >
            <Button className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base">
              <ItemContainer>
                <ItemLabel>
                  <ItemLabelText>
                    {m.settings_clash_latency_test_label()}
                  </ItemLabelText>

                  <ItemLabelDescription>
                    {`${savedUrl || DEFAULT_LATENCY_TEST_URL}`}
                  </ItemLabelDescription>
                </ItemLabel>

                <ArrowForwardIosRounded />
              </ItemContainer>
            </Button>
          </ModalTrigger>
        </SettingsCardContent>

        <ModalContent dismissible={!isSubmitting}>
          <Card className="flex w-96 max-w-[calc(100vw-2rem)] flex-col">
            <CardHeader>
              <ModalTitle>{m.settings_clash_latency_test_label()}</ModalTitle>
            </CardHeader>

            <CardContent className="flex flex-col gap-6">
              <LatencyUrlForm form={urlForm} onSubmit={handleApply} />
            </CardContent>

            <CardFooter className="gap-2">
              <Button
                variant="flat"
                onClick={handleApply}
                loading={isSubmitting}
                disabled={!isDirty || isSubmitting}
              >
                {m.common_apply()}
              </Button>

              <Button onClick={handleReset} disabled={!isDirty || isSubmitting}>
                {m.common_reset()}
              </Button>

              <ModalClose disabled={isSubmitting}>
                {m.common_close()}
              </ModalClose>
            </CardFooter>
          </Card>
        </ModalContent>
      </>
    </SettingsCard>
  );
}

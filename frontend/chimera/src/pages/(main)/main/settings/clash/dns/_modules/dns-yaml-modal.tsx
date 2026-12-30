import { Button } from '@chimera/ui/button';
import { Card, CardContent, CardFooter, CardHeader } from '@chimera/ui/card';
import {
  Modal,
  ModalClose,
  ModalContent,
  ModalTitle,
  ModalTrigger,
  useModal,
} from '@chimera/ui/modal';
import { cn } from '@chimera/utils';
import DataObjectRounded from '~icons/material-symbols/data-object-rounded';
import { useMemo, useState } from 'react';
import { useDnsEdits } from '@/hooks/use-dns-settings';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { dnsDraftFromYaml, dnsDraftToYaml } from '@/utils/dns-yaml';
import { useDnsDraft } from './dns-draft';

function DnsYamlEditor() {
  const { draft, replaceDraft } = useDnsDraft();
  const { setOpen } = useModal();
  const current = useMemo(() => dnsDraftToYaml(draft), [draft]);
  const {
    draft: text,
    setDraft: setText,
    dirty,
    confirmSave,
  } = useDnsEdits(draft, current);
  const [error, setError] = useState<string | null>(null);

  const handleApply = useLockFn(async () => {
    try {
      if (dirty) {
        const next = dnsDraftFromYaml(text, draft);
        if (!(await confirmSave())) return;
        replaceDraft(next);
      }
      setOpen(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  });

  return (
    <Card className="w-[min(40rem,90vw)]" data-slot="dns-yaml-editor">
      <CardHeader>
        <ModalTitle>{m.settings_clash_dns_yaml_title()}</ModalTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-2">
        <textarea
          className={cn(
            'h-[60vh] w-full resize-none rounded-lg p-3',
            'bg-surface-variant/30 dark:bg-surface text-on-surface',
            'font-mono text-sm outline-hidden',
            'focus-visible:ring-primary focus-visible:ring-2',
          )}
          aria-label={m.settings_clash_dns_yaml_title()}
          spellCheck={false}
          value={text}
          onChange={(event) => {
            setText(event.target.value);
            setError(null);
          }}
          data-slot="dns-yaml-editor-input"
        />
        {error && (
          <p className="text-error text-sm" data-slot="dns-yaml-editor-error">
            {error}
          </p>
        )}
      </CardContent>
      <CardFooter className="gap-2">
        <Button
          data-slot="dns-yaml-editor-apply"
          variant="flat"
          onClick={handleApply}
        >
          {m.settings_clash_dns_yaml_apply()}
        </Button>
        <ModalClose>{m.common_cancel()}</ModalClose>
      </CardFooter>
    </Card>
  );
}

/** Edits the draft as YAML; saving stays with the page. */
export default function DnsYamlModal() {
  return (
    <Modal>
      <ModalTrigger asChild>
        <Button
          className="flex items-center gap-1 px-4"
          data-slot="dns-yaml-editor-trigger"
          variant="stroked"
        >
          <DataObjectRounded className="size-5" />
          <span>{m.settings_clash_dns_yaml_edit_draft()}</span>
        </Button>
      </ModalTrigger>
      <ModalContent>
        <DnsYamlEditor />
      </ModalContent>
    </Modal>
  );
}

import { nativeCommands as rpc } from '@chimera/interface';
import { ItemAction, ItemGroup, ItemSection } from '@chimera/ui/item-group';
import DataObjectRounded from '~icons/material-symbols/data-object-rounded';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { useDnsDraft } from './dns-draft';

/**
 * Opens the editor window for the DNS and Hosts settings. The window edits the
 * saved settings, not this page's draft, so an edited draft comes first.
 */
export default function DnsYamlEntry() {
  const { dirty } = useDnsDraft();

  const handleOpen = useLockFn(async () => {
    if (dirty) {
      message(m.settings_clash_dns_yaml_unsaved_notice(), { kind: 'warning' });
      return;
    }

    try {
      await rpc.createEditorWindow('dns-hosts', null);
    } catch (error) {
      message(formatError(error), { kind: 'error' });
    }
  });

  return (
    <ItemSection data-slot="dns-yaml-entry">
      <ItemGroup>
        <ItemAction
          leading={<DataObjectRounded />}
          title={m.settings_clash_dns_yaml_open()}
          onClick={handleOpen}
        />
      </ItemGroup>
    </ItemSection>
  );
}

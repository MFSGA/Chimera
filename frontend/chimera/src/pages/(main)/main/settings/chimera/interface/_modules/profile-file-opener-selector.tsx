import {
  CHIMERA_SETTING_QUERY_KEY,
  invokeMutation,
  mutations,
  useSetting,
  type ProfileFileOpener,
} from '@chimera/interface';
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemTitle,
  ItemTrailing,
} from '@chimera/ui/item-group';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@chimera/ui/select';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { OS as clientOs } from '@/consts';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export default function ProfileFileOpenerSelector() {
  const { value } = useSetting('profile_file_opener');
  const queryClient = useQueryClient();
  const command = mutations.setProfileFileOpener;
  const update = useMutation({
    mutationKey: command.mutationKey,
    mutationFn: (opener: ProfileFileOpener) =>
      invokeMutation(command, { opener }),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: [CHIMERA_SETTING_QUERY_KEY],
      }),
  });

  const options = [
    {
      type: 'system_default',
      label: m.settings_user_interface_file_opener_default(),
    },
    { type: 'vs_code', label: 'VS Code' },
    { type: 'zed', label: 'Zed' },
    { type: 'notepad_plus_plus', label: 'Notepad++' },
    { type: 'custom', label: m.settings_user_interface_file_opener_custom() },
  ] as const;

  const handleSelect = useLockFn(async (type: ProfileFileOpener['type']) => {
    try {
      if (type === 'custom') {
        const path = await invokeMutation(mutations.openNativeFileDialog, {
          title: m.settings_user_interface_file_opener_custom(),
          filters:
            clientOs === 'windows'
              ? [
                  {
                    name: m.settings_user_interface_file_opener_custom(),
                    extensions: ['exe'],
                  },
                ]
              : [],
        });
        if (path) await update.mutateAsync({ type, path });
        return;
      }
      await update.mutateAsync({ type });
    } catch (error) {
      await message(formatError(error), {
        title: m.settings_user_interface_file_opener(),
        kind: 'error',
      });
    }
  });

  return (
    <Item data-slot="profile-file-opener-selector">
      <ItemContent>
        <ItemTitle>{m.settings_user_interface_file_opener()}</ItemTitle>
        {value?.type === 'custom' ? (
          <ItemDescription className="truncate">{value.path}</ItemDescription>
        ) : null}
      </ItemContent>

      <ItemTrailing>
        <Select
          variant="chip"
          value={value?.type}
          disabled={!value || update.isPending}
          onValueChange={(type) =>
            handleSelect(type as ProfileFileOpener['type'])
          }
        >
          <SelectTrigger aria-label={m.settings_user_interface_file_opener()}>
            <SelectValue />
          </SelectTrigger>

          <SelectContent>
            {options
              .filter(
                (option) =>
                  option.type !== 'notepad_plus_plus' || clientOs === 'windows',
              )
              .map(({ type, label }) => (
                <SelectItem key={type} value={type}>
                  {label}
                </SelectItem>
              ))}
          </SelectContent>
        </Select>
      </ItemTrailing>
    </Item>
  );
}

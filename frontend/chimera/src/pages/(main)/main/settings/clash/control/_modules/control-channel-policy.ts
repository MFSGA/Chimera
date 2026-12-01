import type {
  ClashConfigPatch_Serialize,
  ClashControlChannel,
} from '@chimera/interface';

// HTTP-only must never retain the IPC-only preference that disables HTTP.
export function controlChannelPatch(
  channel: ClashControlChannel,
): ClashConfigPatch_Serialize {
  return channel === 'http_only'
    ? {
        clash_control_channel: channel,
        clash_ipc_disable_http_controller: false,
      }
    : { clash_control_channel: channel };
}

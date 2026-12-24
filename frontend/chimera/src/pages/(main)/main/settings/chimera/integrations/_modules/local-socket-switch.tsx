import { useRemoteAccess } from '@chimera/interface';
import { ItemSwitch } from '@chimera/ui/item-group';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';

function LocalSocketDescription({
  enabled,
  socket,
}: {
  enabled: boolean;
  socket: ReturnType<typeof useRemoteAccess>;
}) {
  if (socket.updateLocalSocket.error) {
    return (
      <span className="text-error" role="alert">
        {m.settings_integrations_local_socket_failed({
          error: formatError(socket.updateLocalSocket.error),
        })}
      </span>
    );
  }

  if (socket.socketStatus.data?.fault) {
    return (
      <span className="text-error" role="alert">
        {m.settings_integrations_local_socket_fault()}
      </span>
    );
  }

  if (socket.socketStatus.isError || socket.settings.isError) {
    return (
      <span className="text-error" role="alert">
        {m.settings_integrations_local_socket_status_error()}
      </span>
    );
  }

  if (!enabled) {
    return (
      <span className="text-on-surface-variant">
        {m.settings_integrations_local_socket_off()}
      </span>
    );
  }

  return m.settings_integrations_local_socket_on();
}

/**
 * Lets programs of this system user, the command-line tool and the agents that run it, reach the
 * app through its local socket. It is off by default, and the tool cannot turn it on itself
 * because it connects through it.
 */
export default function LocalSocketSwitch() {
  const socket = useRemoteAccess();

  // The committed setting: a listener that failed to bind leaves it on, and the user can still
  // turn it off.
  const enabled = socket.localSocket?.enabled ?? false;

  return (
    <ItemSwitch
      data-slot="integrations-local-socket"
      title={m.settings_integrations_local_socket_title()}
      description={<LocalSocketDescription enabled={enabled} socket={socket} />}
      checked={enabled}
      disabled={socket.settings.isError || socket.localSocket == null}
      loading={socket.updateLocalSocket.isPending}
      onCheckedChange={(next) =>
        socket.updateLocalSocket.mutate({ enabled: next })
      }
    />
  );
}

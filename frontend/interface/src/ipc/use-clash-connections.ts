import { useState } from 'react';
import {
  useClashWSHistory,
  useClashWSStatus,
} from '../provider/clash-ws-provider';
import { useRpc } from '../provider/rpc-provider';

export type ClashConnectionsSnapshot =
  import('./bindings').ClashConnectionsSummary;

export type ClashConnectionItem = {
  id: string;
  metadata: ClashConnectionMetadata;
  upload: number;
  download: number;
  start: string;
  chains: string[];
  rule: string;
  rulePayload: string;
};

export type ClashConnectionMetadata = {
  network: string;
  type: string;
  host: string;
  sourceIP: string;
  sourcePort: string;
  destinationPort: string;
  destinationIP?: string;
  destinationIPASN?: string;
  process?: string;
  processPath?: string;
  dnsMode?: string;
  dscp?: number;
  inboundIP?: string;
  inboundName?: string;
  inboundPort?: string;
  inboundUser?: string;
  remoteDestination?: string;
  sniffHost?: string;
  specialProxy?: string;
  specialRules?: string;
};

/** Mutation lifecycle is independent of high-frequency connection snapshots. */
export const useDeleteClashConnections = () => {
  const rpc = useRpc();
  const [deleteError, setDeleteError] = useState<unknown>(null);
  const [isDeleting, setIsDeleting] = useState(false);

  return {
    isPending: isDeleting,
    error: deleteError,
    mutateAsync: async (id?: string | null) => {
      setIsDeleting(true);
      setDeleteError(null);

      try {
        await rpc.clashApiDeleteConnections(id ?? null);
      } catch (error) {
        setDeleteError(error);
        throw error;
      } finally {
        setIsDeleting(false);
      }
    },
  };
};

export const useClashConnections = () => {
  const connections = useClashWSHistory('connections');
  const { isLoading, error } = useClashWSStatus();
  const deleteConnections = useDeleteClashConnections();

  return {
    data: connections,
    isLoading,
    error,
    deleteConnections,
  };
};

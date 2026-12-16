/** The detailed viewer requires the complete sensitive read surface, not merely logs:read. */
export function canReadLogBodies(canCall: (name: string) => boolean) {
  return ['get_core_log_status', 'query_core_logs', 'get_core_log'].every(
    canCall,
  );
}

/** A complete server-owned file session requires open/close and its selected query. */
export function canReadFileLogs(canCall: (name: string) => boolean) {
  return (
    ['list_log_files', 'open_log_session', 'close_log_session'].every(
      canCall,
    ) &&
    (canCall('query_logs_summary') || canCall('query_logs'))
  );
}
export function canReadFileLogBodies(canCall: (name: string) => boolean) {
  return canReadFileLogs(canCall) && canCall('query_logs');
}

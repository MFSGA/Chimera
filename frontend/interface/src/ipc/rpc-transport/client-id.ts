const CLIENT_ID_STORAGE_KEY = 'chimera-client-id';

// Identifies this tab when `sessionStorage` is unavailable.
let memoryClientId: string | null = null;

/**
 * The opaque per-tab identifier sent as `X-Chimera-Client-Id`, so that
 * concurrent tabs of one principal own independent resources. It lives in
 * `sessionStorage`: a tab keeps it across reloads, and tabs never share it.
 */
export function getClientId(): string {
  try {
    const stored = sessionStorage.getItem(CLIENT_ID_STORAGE_KEY);
    if (stored) return stored;
    const created = newClientId();
    sessionStorage.setItem(CLIENT_ID_STORAGE_KEY, created);
    return created;
  } catch {
    // Non-DOM and private contexts: stay stable for this runtime only.
    memoryClientId ??= newClientId();
    return memoryClientId;
  }
}

/** `EventSource` cannot send headers, so streams carry the id in the URL. */
export function withClientId(path: string): string {
  const separator = path.includes('?') ? '&' : '?';
  return `${path}${separator}client_id=${encodeURIComponent(getClientId())}`;
}

function newClientId(): string {
  if (typeof crypto.randomUUID === 'function') return crypto.randomUUID();
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = Array.from(bytes, (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('');
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

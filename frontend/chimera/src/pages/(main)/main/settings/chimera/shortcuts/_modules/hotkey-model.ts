export type HotkeyMap = Record<string, string[]>;

export function parseHotkeyMap(strings: string[]): HotkeyMap {
  const map: HotkeyMap = Object.create(null);
  for (const text of strings) {
    const comma = text.indexOf(',');
    if (comma < 1) continue;
    const func = text.slice(0, comma).trim();
    const keys = text.slice(comma + 1).trim();
    if (!func || !keys) continue;
    map[func] = keys.split('+').map((key) => (key === 'PLUS' ? '+' : key));
  }
  return map;
}

export function serializeHotkeyMap(map: HotkeyMap): string[] {
  return Object.entries(map)
    .filter(([, keys]) => keys.length > 0)
    .map(
      ([func, keys]) =>
        func + ',' + keys.map((key) => (key === '+' ? 'PLUS' : key)).join('+'),
    );
}

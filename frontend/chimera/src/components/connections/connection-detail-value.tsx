import { sentenceCase } from 'change-case';

const isObject = (value: unknown): value is Record<string, unknown> =>
  value !== null && typeof value === 'object' && !Array.isArray(value);

export function ConnectionDetailValue({
  value,
  label = sentenceCase,
}: {
  value: unknown;
  label?: (key: string) => string;
}) {
  if (Array.isArray(value)) {
    if (!value.length) return <>—</>;
    if (value.every((entry) => entry === null || typeof entry !== 'object')) {
      return <span>{value.join(' / ')}</span>;
    }
    return (
      <ol className="divide-outline-variant/50 min-w-0 divide-y">
        {value.map((entry, index) => (
          <li key={index} className="py-2 first:pt-0 last:pb-0">
            <ConnectionDetailValue value={entry} label={label} />
          </li>
        ))}
      </ol>
    );
  }
  if (!isObject(value)) return <span>{String(value ?? '—')}</span>;
  const fields = Object.entries(value);
  if (!fields.length) return <>—</>;
  return (
    <dl className="bg-surface-variant/40 space-y-1 rounded-xl px-3 py-2 text-sm">
      {fields.map(([key, entry]) => (
        <div key={key} className="flex flex-wrap gap-x-3">
          <dt className="text-on-surface-variant font-sans">{label(key)}</dt>
          <dd className="min-w-0 flex-1 basis-32 font-mono wrap-anywhere">
            <ConnectionDetailValue value={entry} label={label} />
          </dd>
        </div>
      ))}
    </dl>
  );
}

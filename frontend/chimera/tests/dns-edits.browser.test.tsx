// docs/testing/contracts/dns-hosts-editor.md. A rerender represents the
// shared settings query receiving another window's saved document.
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { renderHook } from 'vitest-browser-react';
import { useDnsEdits, type DnsDraft } from '@/hooks/use-dns-settings';
import { dnsDraftToYaml } from '@/utils/dns-yaml';
import { ask } from '@/utils/notification';
import { SAVED } from './dns-fixture';

vi.mock('@chimera/interface', () => ({ useClashSettings: vi.fn() }));
vi.mock('@/utils/notification', () => ({ ask: vi.fn() }));

const documentWith = (ip: string): DnsDraft => ({
  ...SAVED,
  hosts: { 'router.test': ip },
});

test('clean YAML follows a new save while a page edit survives and requires confirmation', async ({
  onTestFinished,
}) => {
  const original = documentWith('192.0.2.1');
  const saved = documentWith('192.0.2.2');
  const edited = documentWith('192.0.2.3');
  const hook = await renderHook(
    ({ value }: { value: DnsDraft } = { value: original }) => ({
      yaml: useDnsEdits(value, dnsDraftToYaml(value)),
      page: useDnsEdits(value, value),
    }),
    { initialProps: { value: original } },
  );
  onTestFinished(() => hook.unmount());
  const confirm = vi
    .mocked(ask)
    .mockReset()
    .mockResolvedValueOnce(false)
    .mockResolvedValueOnce(true);
  act(() => hook.result.current.page.setDraft(edited));
  await hook.rerender({ value: saved });

  expect(hook.result.current.yaml.draft).toContain('192.0.2.2');
  expect(hook.result.current.yaml.dirty).toBe(false);
  expect(hook.result.current.page.draft).toEqual(edited);
  expect(hook.result.current.page.dirty).toBe(true);
  expect(await hook.result.current.page.confirmSave()).toBe(false);
  expect(hook.result.current.page.draft).toEqual(edited);
  expect(await hook.result.current.page.confirmSave()).toBe(true);
  expect(confirm).toHaveBeenCalledTimes(2);
});

test('a pending YAML edit survives a new save and retains its formatting after confirmation', async ({
  onTestFinished,
}) => {
  const original = documentWith('192.0.2.1');
  const saved = documentWith('192.0.2.2');
  const edited = documentWith('192.0.2.3');
  const text = '# LAN\n' + dnsDraftToYaml(edited);
  const hook = await renderHook(
    ({ value }: { value: DnsDraft } = { value: original }) =>
      useDnsEdits(value, dnsDraftToYaml(value)),
    { initialProps: { value: original } },
  );
  onTestFinished(() => hook.unmount());
  const confirm = vi.mocked(ask).mockReset().mockResolvedValueOnce(true);
  act(() => hook.result.current.setDraft(text));
  await hook.rerender({ value: saved });
  expect(hook.result.current.draft).toBe(text);
  expect(hook.result.current.dirty).toBe(true);
  expect(await hook.result.current.confirmSave()).toBe(true);
  expect(confirm).toHaveBeenCalledOnce();

  await hook.rerender({ value: edited });
  act(() => hook.result.current.markSaved(edited));
  expect(hook.result.current.dirty).toBe(false);
  expect(hook.result.current.draft).toBe(text);
});

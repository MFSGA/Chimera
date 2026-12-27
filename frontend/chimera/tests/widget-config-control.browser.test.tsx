import '@/assets/styles/tailwind.css';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { useLayoutEffect, useRef, useState } from 'react';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { DashboardProvider } from '@/components/widgets/provider';
import { WidgetId } from '@/components/widgets/widget-config';
import { WidgetConfigControl } from '@/components/widgets/widget-config-control';
import * as m from '@/paraglide/messages';

// Isolate the storage boundary. The dashboard, menu, trigger and Motion are real.
const save = vi.hoisted(() => vi.fn());
vi.mock('@chimera/interface', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@chimera/interface')>()),
  useKvStorage: (_key: string, initial: unknown) => [
    initial,
    save,
    { isLoading: false, readError: null },
  ],
}));

test('a widget leaving edit mode immediately disables its trigger before removal', async () => {
  const selector = '[data-slot="widget-config-trigger"]';
  const exit: { disabled: boolean; inert: boolean; hidden: string | null }[] =
    [];

  function Widget() {
    const [editing, setEditing] = useState(true);
    const host = useRef<HTMLDivElement>(null);
    // Observe the exit commit itself, before the browser click can finish.
    useLayoutEffect(() => {
      if (editing) return;
      const container = host.current!;
      const observe = () => {
        const trigger = container.querySelector<HTMLButtonElement>(selector);
        if (!trigger) return;
        const surface = trigger.closest<HTMLElement>('[inert]');
        exit.push({
          disabled: trigger.disabled,
          inert: surface?.inert ?? false,
          hidden: surface?.getAttribute('aria-hidden') ?? null,
        });
      };
      observe();
      const changes = new MutationObserver(observe);
      changes.observe(container, {
        subtree: true,
        childList: true,
        attributeFilter: ['disabled', 'inert', 'aria-hidden'],
      });
      return () => changes.disconnect();
    }, [editing]);
    return (
      <>
        <button type="button" onClick={() => setEditing(false)}>
          Finish editing
        </button>
        <div
          ref={host}
          style={{ position: 'relative', width: 260, height: 160 }}
        >
          <WidgetConfigControl
            id="traffic-down"
            type={WidgetId.TrafficDown}
            isActive={editing}
          />
        </div>
      </>
    );
  }

  const view = await render(
    <DashboardProvider>
      <TooltipProvider>
        <Widget />
      </TooltipProvider>
    </DashboardProvider>,
  );
  const trigger = view.getByRole('button', {
    name: m.dashboard_widget_config_title(),
  });
  await expect.element(trigger).toBeVisible();
  await expect.element(trigger).toBeEnabled();
  const original = trigger.element();
  expect(view.container.querySelector(selector)).toBe(original);
  await view.getByRole('button', { name: 'Finish editing' }).click();

  // A hidden button would also disappear from an accessibility lookup.
  await expect.poll(() => view.container.querySelector(selector)).toBeNull();
  expect(original.isConnected).toBe(false);
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
    expect(exit.length).toBeGreaterThan(0);
  }
  for (const state of exit) {
    expect(state).toEqual({ disabled: true, inert: true, hidden: 'true' });
  }
  expect(save).not.toHaveBeenCalled();
});

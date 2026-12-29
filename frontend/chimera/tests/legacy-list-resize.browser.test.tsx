import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import { createTheme, ThemeProvider } from '@mui/material';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page } from 'vitest/browser';
import { Route as Logs } from '@/pages/(legacy)/logs';
import { Route as Rules } from '@/pages/(legacy)/rules';

const rows = Array.from({ length: 150 }, (_, index) => ({
  id: String(index),
  type: 'info',
  payload: `row-${index} ${'long enough to wrap '.repeat(3 + (index % 6))}`,
  proxy: 'DIRECT',
}));
vi.mock('@chimera/interface', () => ({
  useClashLogs: () => ({ data: rows }),
  useClashRules: () => ({ data: { rules: rows } }),
}));

const theme = createTheme({ cssVariables: true });

function List({ route }: { route: string }) {
  const Page = (route === 'rules' ? Rules : Logs).options.component!;
  return (
    <ThemeProvider theme={theme}>
      <div style={{ width: '100vw', height: '100vh' }}>
        <Page />
      </div>
    </ThemeProvider>
  );
}

// Hover attaches the scrollbar's content observer. Wrapping tall rows used
// to change that content's height during the same ResizeObserver delivery.
test.each(['rules', 'logs'])(
  'legacy %s keeps its edge row in view without resize errors',
  async (route) => {
    const search =
      route === 'rules'
        ? vi.spyOn(Rules, 'useSearch').mockReturnValue({})
        : undefined;
    const original = [window.innerWidth, window.innerHeight] as const;
    const errors: string[] = [];
    const onError = (e: ErrorEvent) => {
      if (e.message.includes('ResizeObserver')) errors.push(e.message);
    };
    window.addEventListener('error', onError);
    try {
      await page.viewport(900, 550);
      const screen = await render(<List route={route} />);
      const row = screen.getByText(route === 'rules' ? /row-0 / : /row-149 /);
      await expect.element(row).toBeInViewport();
      await row.hover();
      for (const [width, height] of [
        [720, 550],
        [880, 550],
        [680, 550],
        [900, 550],
        [730, 550],
        [730, 290],
      ]) {
        await page.viewport(width, height);
        await new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        );
      }
      await expect.element(row).toBeInViewport();
      expect(errors).toEqual([]);
    } finally {
      window.removeEventListener('error', onError);
      search?.mockRestore();
      await page.viewport(...original);
    }
  },
);

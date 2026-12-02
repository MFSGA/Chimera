import { useSuspenseQuery } from '@tanstack/react-query';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useCallback, useEffect } from 'react';
import { isMacOS } from '@/consts';

const appWindow = getCurrentWebviewWindow();
const IS_MAXIMIZED_QUERY_KEY = 'isMaximized';

export default function useWindowMaximized() {
  const { data: isMaximized, refetch } = useSuspenseQuery({
    queryKey: [IS_MAXIMIZED_QUERY_KEY],
    queryFn: () =>
      isMacOS ? appWindow.isFullscreen() : appWindow.isMaximized(),
  });

  const handleToggleMaximize = useCallback(async () => {
    await appWindow.toggleMaximize();
    await refetch();
  }, [refetch]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const onResize = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        void refetch({ cancelRefetch: false });
      }, 100);
    };
    window.addEventListener('resize', onResize);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('resize', onResize);
    };
  }, [refetch]);

  return { isMaximized, toggleMaximize: handleToggleMaximize };
}

import { useNativeProxies, useProxyGroupIcons } from '@chimera/interface';
import { cn } from '@chimera/utils';
import { useMemo } from 'react';
import { CacheImage } from '@/components/ui/image';

export default function ProxyIcon({ groupName }: { groupName: string }) {
  const { data: proxies } = useNativeProxies();

  const icons = useProxyGroupIcons();

  const icon = useMemo(() => {
    const proxyInfo = proxies?.groups.find((p) => p.name === groupName);

    return proxyInfo?.iconConfigured ? icons[groupName] : undefined;
  }, [groupName, icons, proxies]);

  return icon ? (
    <CacheImage
      className="size-6"
      loadingClassName="rounded-full"
      icon={icon}
    />
  ) : (
    <div
      className={cn(
        'bg-surface text-secondary grid size-6 place-content-center rounded-full text-[10px]',
      )}
    >
      {groupName?.toLocaleUpperCase().slice(0, 2)}
    </div>
  );
}

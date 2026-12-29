import { isTauri, nativeCommands as rpc } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useLockFn } from '@/hooks/use-lock-fn';
import {
  SettingsCard,
  SettingsCardAnimatedItem,
  SettingsCardContent,
  SettingsCardHeader,
} from '../../_modules/settings-card';

export default function WindowDebug() {
  const currentWindow = isTauri() ? getCurrentWebviewWindow().label : null;

  const handleCreateEditorWindow = useLockFn(async () => {
    await rpc.createEditorWindow('profile', 'test');
  });

  const handleCreateDebugTrayMenuWindow = useLockFn(async () => {
    await rpc.createDebugTrayMenuWindow();
  });

  // These controls drive native Tauri windows; no other runtime has them.
  if (!currentWindow) return null;

  return (
    <SettingsCard asChild>
      <SettingsCardAnimatedItem>
        <SettingsCardHeader>Window Debug Utils</SettingsCardHeader>

        <SettingsCardContent>
          <div className="flex items-center gap-1 select-text">
            <span>Current Window Label:</span>
            <span className="font-mono font-bold">{currentWindow}</span>
          </div>

          <div className="flex items-center gap-2">
            <Button variant="flat" onClick={handleCreateEditorWindow}>
              Create Test Editor Window
            </Button>
            <Button variant="flat" onClick={handleCreateDebugTrayMenuWindow}>
              Create Persistent Tray Menu Window
            </Button>
          </div>
        </SettingsCardContent>
      </SettingsCardAnimatedItem>
    </SettingsCard>
  );
}

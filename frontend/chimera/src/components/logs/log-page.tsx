import ClearLogButton from './clear-log-button';
import { LogList } from './log-list';
import { useLogContext } from './log-provider';

export const LogPage = ({
  viewportElement,
}: {
  viewportElement: HTMLElement | null;
}) => {
  const { logLevel, filterText } = useLogContext();
  return (
    <>
      <LogList
        key={`${logLevel}:${filterText}`}
        viewportElement={viewportElement}
      />

      <ClearLogButton />
    </>
  );
};

export default LogPage;

import { useDeepLinkImport } from '@/hooks/use-deep-link-import';

export const SchemeProvider = () => {
  useDeepLinkImport();
  return null;
};

export default SchemeProvider;

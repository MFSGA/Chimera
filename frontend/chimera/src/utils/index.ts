/* eslint-disable @typescript-eslint/no-explicit-any */
import { includes, isArray, isObject, isString, some } from 'lodash-es';

export async function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function formatError(err: unknown): string {
  if (
    err &&
    typeof err === 'object' &&
    'kind' in err &&
    err.kind === 'application_error' &&
    'message' in err &&
    typeof err.message === 'string'
  ) {
    return 'Error: ' + err.message.replace(/https?:\/\/[^\s]+/gi, '[…]');
  }
  return `Error: ${err instanceof Error ? err.message : String(err)}`;
}

export const containsSearchTerm = (obj: any, term: string): boolean => {
  if (!obj || !term) return false;

  if (isString(obj)) {
    return includes(obj.toLowerCase(), term.toLowerCase());
  }

  if (isObject(obj) || isArray(obj)) {
    return some(obj, (value: any) => containsSearchTerm(value, term));
  }

  return false;
};

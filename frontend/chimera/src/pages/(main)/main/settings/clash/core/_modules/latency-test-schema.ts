import { z } from 'zod';
import * as m from '@/paraglide/messages';

// Matches ChimeraAppConfig::default; empty restores the native default.
export const DEFAULT_LATENCY_TEST_URL = 'http://www.gstatic.com/generate_204';
export const latencyUrlSchema = z.object({
  url: z
    .string()
    .trim()
    .refine(
      (value) => {
        if (!value) return true;
        try {
          return ['http:', 'https:'].includes(new URL(value).protocol);
        } catch {
          return false;
        }
      },
      { error: () => m.settings_clash_latency_test_invalid_url() },
    ),
});

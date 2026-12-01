import {
  partsText,
  stepKind,
  stepSubject,
  type ProfileLookup,
} from '@/components/profile-label';
import * as m from '@/paraglide/messages';
import { PROFILE_TYPE_NAMES } from '../../_modules/consts';
import { profileTypeOf } from '../../_modules/utils';
import {
  chainPosition,
  FINAL_KEY,
  type Stage,
  type Step,
  type StepStatus,
} from './inspect-steps';

export function stageLabel(stage: Stage): string {
  switch (stage) {
    case 'source':
      return m.inspect_stage_source();
    case 'profile':
      return m.inspect_stage_profile();
    case 'global':
      return m.inspect_stage_global();
    case 'chimera':
      return m.inspect_stage_chimera();
    case 'result':
      return m.inspect_stage_result();
  }
}

/** Name the subject, with the kind as the fallback. */
export function stepHeadline(step: Step, profiles: ProfileLookup): string {
  if (step.key === FINAL_KEY) return m.inspect_final_config();
  const subject = stepSubject(step.node.tag);
  return subject === undefined
    ? stepKind(step.node.tag)
    : partsText([subject], profiles);
}

export function stepSub(step: Step, steps: Step[], profiles: ProfileLookup) {
  if (step.key === FINAL_KEY) return m.inspect_note_final();
  const tag = step.node.tag;
  const position = chainPosition(steps, step);
  const profile =
    tag.kind === 'scoped_transform' || tag.kind === 'global_transform'
      ? profiles.get(tag.data.transform_profile_id)
      : undefined;
  const type = profile
    ? PROFILE_TYPE_NAMES[profileTypeOf(profile)]
    : stepKind(tag);
  return position && position.total > 1
    ? m.inspect_step_sub_position({ type, ...position })
    : type;
}

/** What a status icon says to a screen reader. */
export function statusLabel(status: StepStatus): string {
  switch (status) {
    case 'start':
      return m.inspect_status_start();
    case 'changed':
      return m.inspect_status_changed();
    case 'unchanged':
      return m.inspect_status_unchanged();
    case 'warn':
      return m.inspect_status_warn();
    case 'error':
      return m.inspect_status_error();
    case 'final':
      return m.inspect_status_final();
    case 'core':
      return m.inspect_status_core();
  }
}

/** The note at the end of a row: how much the step changed. */
export function stepMeta(step: Step, matched: boolean) {
  if (matched) return m.inspect_step_matches();
  if (step.key === FINAL_KEY) return undefined;
  if (step.status === 'start') return m.inspect_step_start();
  return (step.changedCount ?? 0) > 0
    ? m.inspect_step_fields({ count: step.changedCount! })
    : m.inspect_step_unchanged();
}

import type { Script as ScriptOf } from '@rox-one/muppet/core/code';
import type { WorldContext } from './state.ts';

/** What a script's `main` is given in the eval: every script annotates it with this. */
export type Script = ScriptOf<WorldContext>;

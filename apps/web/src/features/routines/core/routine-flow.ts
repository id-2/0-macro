// Presentation-only projection. Never reconstruct a RoutineProgram from this graph.
type Step =
  | { readonly kind: 'code'; readonly title: string }
  | { readonly kind: 'agent' };

type Revision = { readonly scheduleId: string; readonly revision: number };

export type FlowBinding = Revision & {
  readonly nodeIds: readonly string[];
};

function checkIdentity(identity: Revision) {
  if (
    !identity.scheduleId.trim() ||
    !Number.isSafeInteger(identity.revision) ||
    identity.revision < 0
  )
    throw new Error('invalid_revision');
}

function checkIds(ids: readonly string[], count: number) {
  if (!count || ids.length !== count || new Set(ids).size !== count)
    throw new Error('invalid_node_ids');
  for (const id of ids)
    if (typeof id !== 'string' || !id.trim())
      throw new Error('invalid_node_ids');
}

// Persist this once per revision. On a semantic edit pass the preserved IDs
// in the new step order. Never mint them in the render loop.
export function makeFlowBinding(
  identity: Revision,
  nodeIds: readonly string[]
): FlowBinding {
  checkIdentity(identity);
  checkIds(nodeIds, nodeIds.length);
  return Object.freeze({
    scheduleId: identity.scheduleId,
    revision: identity.revision,
    nodeIds: Object.freeze([...nodeIds]),
  });
}

export function projectRoutine(
  routine: Revision & {
    readonly name: string;
    readonly steps: readonly Step[];
  },
  binding: FlowBinding,
  agentLabel: string
) {
  checkIdentity(routine);
  if (
    binding.scheduleId !== routine.scheduleId ||
    binding.revision !== routine.revision
  )
    throw new Error('stale_binding');
  checkIds(binding.nodeIds, routine.steps.length);
  const entryNodeId = binding.nodeIds[0];
  if (!entryNodeId) throw new Error('missing_entry');
  const nodes = binding.nodeIds.map((id, i) => {
    const step = routine.steps[i];
    if (!step || (step.kind !== 'code' && step.kind !== 'agent'))
      throw new Error('unsupported_step');
    return {
      id,
      label: step.kind === 'code' ? step.title : agentLabel,
      kind: 'step' as const,
    };
  });
  const edges: { from: string; to: string }[] = [];
  let previous = entryNodeId;
  for (const node of nodes.slice(1)) {
    edges.push({ from: previous, to: node.id });
    previous = node.id;
  }
  return {
    id: routine.scheduleId,
    name: routine.name,
    entryNodeId,
    nodes,
    edges,
  };
}

// Only canonical top-level StepPath values are safe to use as offsets.
// The caller obtains the schedule ID from the enclosing history query.
export function runStepNodeId(
  binding: FlowBinding,
  run: Revision,
  path: string
) {
  if (
    run.scheduleId !== binding.scheduleId ||
    run.revision !== binding.revision
  )
    return;
  if (!/^(0|[1-9][0-9]*)$/.test(path)) return;
  const index = Number(path);
  if (
    !Number.isSafeInteger(index) ||
    String(index) !== path ||
    index >= binding.nodeIds.length
  )
    return;
  return binding.nodeIds[index];
}

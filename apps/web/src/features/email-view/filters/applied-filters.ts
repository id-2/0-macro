/** The parts of a filter group that naming its selection needs. */
type NamedFilterGroup<Id extends string> = {
  id: Id;
  label: string;
  options: readonly { id: string; label: string }[];
};

/** Names the selected options of every group that narrows the folder. */
export function appliedFilterNames<Id extends string>(
  groups: readonly NamedFilterGroup<Id>[],
  selectedIds: (id: Id) => readonly string[]
): { id: Id; label: string; value: string }[] {
  return groups.flatMap((group) => {
    const selected = selectedIds(group.id);
    const names = group.options
      .filter((option) => selected.includes(option.id))
      .map((option) => option.label);
    return names.length > 0
      ? [{ id: group.id, label: group.label, value: names.join(', ') }]
      : [];
  });
}

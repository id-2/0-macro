// Refresh the reviewed, public subset of the v2 catalog. No example data,
// telemetry, user fields, test answers or external resources ship to the chat.
import { readFileSync, writeFileSync } from 'node:fs';

const core = new URL('../src/features/request-builder/core/', import.meta.url);
const catalog = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const profiles = JSON.parse(readFileSync(new URL('request-profiles.json', core), 'utf8'));
const byId = new Map(catalog.items.map(item => [item.id, item]));
const roles = ['prompt', 'rule', 'checklist', 'metric'];
const types = ['workflow', ...roles];
if (!catalog.version.startsWith('2.') || byId.size !== catalog.items.length) {
  throw new Error('Expected a v2 catalog with unique IDs');
}
function instruction(item) {
  if (item.type === 'metric') {
    return [item.title + ' — ' + item.formula + ' (' + item.unit + ').', item.note,
      'Используй только доступные наблюдения. Если данных недостаточно, укажи, чего не хватает.'].filter(Boolean).join(' ');
  }
  if (item.type === 'workflow') {
    return item.steps.map(s => s.action).join(' → ') + '.\n' + item.decisions.join('. ') + '.';
  }
  if (item.type === 'checklist') {
    return item.items.map(i => '• ' + i.question.replace('Diff соответствует объём изменений', 'Изменения соответствуют согласованному объёму')).join('\n');
  }
  return item.body;
}
const cards = catalog.items.filter(item => types.includes(item.type)).map(item => ({
  id: item.id,
  title: item.title,
  text: instruction(item),
  fields: item.type === 'prompt' ? item.fields.map(({ key, label }) => ({ key, label })) : [],
  sources: item.source_refs.map(ref => ref.source_id),
}));
const workflows = profiles.map(profile => {
  const workflow = byId.get(profile.id);
  if (workflow?.type !== 'workflow') throw new Error(profile.id);
  const ids = workflow.relations.map(r => r.target_id);
  // A migration is the only use case for an explicit model profile.
  if (workflow.id === 'W016') {
    ids.push(...catalog.items.filter(i => i.model_profile).map(i => i.id));
  }
  return {
    id: workflow.id,
    ...Object.fromEntries(roles.map(role => {
      const preferred = profile[role];
      if (!preferred.length || preferred.some(id => byId.get(id)?.type !== role)) {
        throw new Error(workflow.id + ' / ' + role);
      }
      return [role, [...new Set([...preferred, ...ids.filter(id => byId.get(id)?.type === role)])]];
    })),
  };
});
const reachable = new Set(workflows.flatMap(w => [w.id, ...roles.flatMap(role => w[role])]));
for (const card of cards) {
  if (!reachable.has(card.id) || !card.text.trim()) throw new Error(card.id);
}
const rows = list => '[\n' + list.map(item => '    ' + JSON.stringify(item)).join(',\n') + '\n  ]';
const output = '{\n  "version": ' + JSON.stringify(catalog.version) +
  ',\n  "workflows": ' + rows(workflows) + ',\n  "cards": ' + rows(cards) + '\n}\n';
writeFileSync(new URL('request-library.json', core), output);

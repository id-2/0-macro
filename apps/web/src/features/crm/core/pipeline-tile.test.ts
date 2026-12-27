import { expect, it } from 'vitest';
import { pipelineToOpen } from './pipeline-tile';

const PIPELINES = [{ id: 'sales' }, { id: 'hiring' }];

it('returns to the pipeline opened last, and to the first when it is gone', () => {
  expect(pipelineToOpen(PIPELINES, 'hiring')?.id).toBe('hiring');
  expect(pipelineToOpen(PIPELINES, 'deleted')?.id).toBe('sales');
  expect(pipelineToOpen(PIPELINES, undefined)?.id).toBe('sales');
});

it('has nothing to open without pipelines', () => {
  expect(pipelineToOpen([], 'sales')).toBeUndefined();
});

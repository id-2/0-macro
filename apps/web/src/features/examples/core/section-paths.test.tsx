import { appRoutesManifest } from '@app/features/agent-navigation/tests/app-routes';
import { homePageSearch } from '@app/features/home/home-page-search';
import { decodePane } from '@app/lib/split-router';
import { expect, it } from 'vitest';
import {
  EXAMPLE_IDS,
  EXAMPLE_SECTION_PATHS,
  EXAMPLE_SECTION_SEARCH,
} from './catalog';
import { examplePath } from './route';

const openedRoute = (path: string) =>
  decodePane(appRoutesManifest(), path.split('/').filter(Boolean))?.matches.at(
    -1
  );

it('opens the section each example leads to', () => {
  const routes = Object.fromEntries(
    Object.entries(EXAMPLE_SECTION_PATHS).map(([section, path]) => [
      section,
      openedRoute(path)?.id,
    ])
  );

  expect(routes).toEqual({
    tasks: 'view-tasks',
    projects: 'tasks-projects',
    drive: 'drive',
    kb: 'view-kb',
    brief: 'view-home',
    mail: 'view-mail',
    agents: 'view-agents',
  });
});

it('names a page that Home can show', () => {
  const view = EXAMPLE_SECTION_SEARCH.brief?.[homePageSearch.namespace]?.view;

  expect(homePageSearch.schema.parse({ view: view?.[0] })).toEqual({
    view: 'brief',
  });
});

it('opens every example by its address', () => {
  for (const id of EXAMPLE_IDS) {
    expect(openedRoute(examplePath(id))).toMatchObject({
      id: 'view-examples',
      params: { exampleId: id },
    });
  }
  expect(openedRoute('/examples')?.id).toBe('view-examples');
});

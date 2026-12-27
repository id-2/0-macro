/**
 * The app's Block tutorial videos that have a product page here. Titles and
 * lengths match the app's `tutorials` messages. The files are served from
 * `public/video/tutorials/`, which the merged documentation also embeds.
 */
export const TUTORIAL_VIDEOS = {
  home: {
    feature: 'Home',
    title: 'Learn how to use Rox Home',
    length: '1:00',
  },
  forms: {
    feature: 'Forms',
    title: 'Learn how to use Rox Forms',
    length: '0:49',
  },
  calendar: {
    feature: 'Calendar',
    title: 'Learn how to use Rox Calendar',
    length: '0:54',
  },
  scheduling: {
    feature: 'Booking Links',
    title: 'Learn how to use Rox Booking Links',
    length: '0:44',
  },
  drive: {
    feature: 'Drive',
    title: 'Learn how to use Rox Drive',
    length: '1:29',
  },
  mail: {
    feature: 'Email',
    title: 'Learn how to use Rox Mail',
    length: '1:42',
  },
  tasks: {
    feature: 'Tasks',
    title: 'Learn how to use Rox Tasks',
    length: '1:57',
  },
  chat: {
    feature: 'Chat',
    title: 'Learn how to use Rox Chat',
    length: '1:30',
  },
  docs: {
    feature: 'Docs',
    title: 'Learn how to use Rox Docs',
    length: '1:15',
  },
  spreadsheets: {
    feature: 'Spreadsheets',
    title: 'Learn how to use Rox Spreadsheets',
    length: '0:56',
  },
  databases: {
    feature: 'Databases',
    title: 'Learn how to use Rox Databases',
    length: '1:05',
  },
  canvas: {
    feature: 'Canvas',
    title: 'Learn how to use Rox Canvas',
    length: '0:50',
  },
  calls: {
    feature: 'Calls',
    title: 'Learn how to use Rox Calls',
    length: '1:10',
  },
  crm: { feature: 'CRM', title: 'Learn how to use Rox CRM', length: '1:26' },
  agents: {
    feature: 'Agents',
    title: 'Learn how to use Rox Agents',
    length: '1:05',
  },
  'teams-admin': {
    feature: 'Teams & Admin',
    title: 'Learn how to use Rox Teams & Admin',
    length: '3:40',
    captions: true,
  },
  github: {
    feature: 'GitHub',
    title: 'Learn how to use Rox with GitHub',
    length: '1:01',
  },
  routines: {
    feature: 'Routines',
    title: 'Learn how to use Rox Routines',
    length: '1:01',
  },
  skills: {
    feature: 'Skills',
    title: 'Learn how to use Rox Skills',
    length: '0:49',
  },
  'company-graph': {
    feature: 'Company graph',
    title: 'Learn how to use Rox Company graph',
    length: '0:47',
    preview: 'benefit',
  },
  'ai-tagging': {
    feature: 'AI tagging',
    title: 'Learn how to use Rox AI tagging',
    length: '0:39',
    preview: 'benefit',
  },
  'automatic-permissions': {
    feature: 'Automatic permissions',
    title: 'Learn how to use Rox Automatic permissions',
    length: '0:42',
    preview: 'benefit',
  },
  'workspace-events': {
    feature: 'Workspace events',
    title: 'Learn how to use Rox Workspace events',
    length: '0:49',
    preview: 'benefit',
  },
  'unified-search': {
    feature: 'Unified search',
    title: 'Learn how to use Rox Unified search',
    length: '0:46',
    preview: 'benefit',
  },
} as const;

export type TutorialVideoId = keyof typeof TUTORIAL_VIDEOS;

/** Who presents the videos, shown on the play button. */
export const TUTORIAL_PRESENTER = 'Jacob Beckerman';

export const tutorialVideoUrl = (id: TutorialVideoId) =>
  `/video/tutorials/${id}.mp4`;

export const tutorialPosterUrl = (id: TutorialVideoId) =>
  `/video/tutorials/${id}-poster.jpg`;

/**
 * Tutorials whose overview frame also exists for the light palette, captured
 * by scripts/capture-light-screens.mjs. The rest show their dark frame on
 * either palette; add an id here together with its `-preview-light.jpg`.
 */
const LIGHT_PREVIEWS: ReadonlySet<TutorialVideoId> = new Set([
  'agents',
  'calendar',
  'calls',
  'chat',
  'crm',
  'docs',
  'drive',
  'github',
  'home',
  'mail',
  'scheduling',
  'tasks',
  'teams-admin',
]);

export const hasLightTutorialPreview = (id: TutorialVideoId) =>
  LIGHT_PREVIEWS.has(id);

/** Overview frame used by the website's shared desktop-window preview. */
export const tutorialPreviewUrl = (id: TutorialVideoId, light = false) =>
  `/video/tutorials/${id}-preview${light && hasLightTutorialPreview(id) ? '-light' : ''}.jpg`;

// The deck templates: Open Design `design-templates/html-ppt-zhangzara-*`,
// MIT, by Zara Zhang (extensions/rox.open-design/ATTRIBUTION). Metadata comes
// with the package chunk; each deck's HTML loads only when it is previewed or
// used.

type TemplateJson = {
  slug: string;
  name: string;
  tagline: string;
  palette: Record<string, string>;
  slide_count: number;
  source: string;
};

export type DeckTemplate = {
  /** Stable id, the upstream slug, e.g. `zhangzara-coral`. */
  id: string;
  name: string;
  tagline: string;
  /** Up to five palette colours, in upstream order. */
  colors: readonly string[];
  slideCount: number;
  author: string;
  license: 'MIT';
  /** The template's original repository page. */
  source: string;
};

const DIR = './vendor/open-design/design-templates';

const metadata = import.meta.glob<TemplateJson>(
  './vendor/open-design/design-templates/*/template.json',
  { eager: true, import: 'default' }
);
const decks = import.meta.glob<string>(
  './vendor/open-design/design-templates/*/example.html',
  { query: '?raw', import: 'default' }
);

const HEX = /^#[0-9a-f]{3,8}$/i;

/** Every template, sorted by name. */
export const DECK_TEMPLATES: readonly DeckTemplate[] = Object.values(metadata)
  .map(
    (json): DeckTemplate => ({
      id: json.slug,
      name: json.name,
      tagline: json.tagline,
      colors: Object.values(json.palette)
        .filter((value) => HEX.test(value))
        .slice(0, 5),
      slideCount: json.slide_count,
      author: 'Zara Zhang',
      license: 'MIT',
      source: json.source,
    })
  )
  .sort((a, b) => a.name.localeCompare(b.name));

/** The template's deck HTML, or undefined for an unknown id. */
export async function loadTemplateDeck(
  id: string
): Promise<string | undefined> {
  const load = decks[`${DIR}/html-ppt-${id}/example.html`];
  return load ? await load() : undefined;
}

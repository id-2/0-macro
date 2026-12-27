import type {
  ThemeCollectionId,
  ThemeColorMode,
  ThemeColorTokens,
  ThemeV3,
} from '../types/themeTypes';

type RgbTuple = [number, number, number];

type RampStep =
  | '0'
  | '5'
  | '10'
  | '20'
  | '30'
  | '40'
  | '50'
  | '60'
  | '70'
  | '80'
  | '90'
  | '100';

type ColorSpec = {
  palette: PaletteName;
  custom?: string;
};

type RoxPaletteDefinition = {
  id: string;
  name: string;
  collection: Exclude<ThemeCollectionId, 'core'>;
  brightness: number;
  inverted: boolean;
  colors: {
    primary: ColorSpec;
    highlight1: ColorSpec;
    highlight2: ColorSpec;
  };
};

export type RoxThemeCollectionMeta = {
  id: Exclude<ThemeCollectionId, 'core'>;
  label: string;
  description: string;
  themeIds: string[];
  themes: ThemeV3[];
};

const COLOR_RAMPS = {
  jade: {
    '0': '#E3FFF3',
    '5': '6,50,37',
    '10': '8,63,46',
    '20': '0,85,61',
    '30': '16,111,77',
    '40': '23,126,86',
    '50': '37,155,105',
    '60': '61,170,124',
    '70': '99,194,154',
    '80': '141,210,181',
    '90': '176,228,206',
    '100': '216,245,233',
  },
  gray: {
    '0': '16,18,20',
    '5': '26,29,33',
    '10': '33,36,40',
    '20': '50,53,56',
    '30': '65,69,73',
    '40': '90,94,99',
    '50': '121,124,129',
    '60': '154,155,158',
    '70': '185,186,189',
    '80': '209,210,211',
    '90': '224,224,224',
    '100': '248,248,248',
  },
  tomato: {
    '0': '53,8,3',
    '5': '90,16,5',
    '10': '110,21,7',
    '20': '130,29,11',
    '30': '162,43,20',
    '40': '181,56,30',
    '50': '208,80,56',
    '60': '216,101,85',
    '70': '223,132,124',
    '80': '231,167,162',
    '90': '239,194,192',
    '100': '247,224,224',
  },
  paprika: {
    '0': '56,13,0',
    '5': '87,21,0',
    '10': '115,29,2',
    '20': '141,39,7',
    '30': '166,55,19',
    '40': '174,68,34',
    '50': '193,94,60',
    '60': '208,118,88',
    '70': '210,146,124',
    '80': '221,173,158',
    '90': '235,202,192',
    '100': '247,229,224',
  },
  tangerine: {
    '0': '56,16,0',
    '5': '92,29,0',
    '10': '122,37,0',
    '20': '152,46,0',
    '30': '180,62,8',
    '40': '191,77,26',
    '50': '213,106,55',
    '60': '218,128,86',
    '70': '228,160,127',
    '80': '231,185,161',
    '90': '240,208,193',
    '100': '247,227,218',
  },
  campfire: {
    '0': '50,22,0',
    '5': '75,34,0',
    '10': '97,44,0',
    '20': '123,58,0',
    '30': '149,71,0',
    '40': '164,80,1',
    '50': '191,101,10',
    '60': '204,119,31',
    '70': '220,157,86',
    '80': '225,178,123',
    '90': '235,207,171',
    '100': '246,232,213',
  },
  honeycomb: {
    '0': '54,30,0',
    '5': '77,44,0',
    '10': '105,63,0',
    '20': '124,76,0',
    '30': '155,97,0',
    '40': '170,108,0',
    '50': '196,131,5',
    '60': '205,150,37',
    '70': '220,172,82',
    '80': '230,188,107',
    '90': '237,209,153',
    '100': '244,233,206',
  },
  sunflower: {
    '0': '47,30,0',
    '5': '76,52,0',
    '10': '103,72,0',
    '20': '126,88,0',
    '30': '160,115,0',
    '40': '179,130,0',
    '50': '210,156,0',
    '60': '222,167,0',
    '70': '230,190,48',
    '80': '230,209,110',
    '90': '238,225,166',
    '100': '247,240,213',
  },
  grass: {
    '0': '21,34,3',
    '5': '33,52,5',
    '10': '42,66,6',
    '20': '53,80,9',
    '30': '71,104,13',
    '40': '85,119,18',
    '50': '110,148,31',
    '60': '128,165,46',
    '70': '157,190,75',
    '80': '183,207,119',
    '90': '209,226,166',
    '100': '234,245,208',
  },
  cilantro: {
    '0': '16,35,16',
    '5': '18,49,17',
    '10': '22,64,18',
    '20': '15,80,5',
    '30': '29,103,11',
    '40': '43,118,22',
    '50': '69,146,42',
    '60': '93,164,66',
    '70': '129,188,105',
    '80': '165,207,148',
    '90': '195,225,183',
    '100': '229,244,222',
  },
  mojito: {
    '0': '0,36,15',
    '5': '10,51,25',
    '10': '13,64,31',
    '20': '16,93,44',
    '30': '24,116,57',
    '40': '33,130,66',
    '50': '54,157,86',
    '60': '77,173,104',
    '70': '115,196,135',
    '80': '156,212,169',
    '90': '187,228,196',
    '100': '221,246,226',
  },
  aquarium: {
    '0': '1,28,35',
    '5': '3,49,58',
    '10': '5,60,72',
    '20': '8,73,86',
    '30': '15,95,110',
    '40': '25,111,126',
    '50': '44,142,155',
    '60': '67,161,171',
    '70': '102,190,196',
    '80': '144,209,212',
    '90': '178,227,228',
    '100': '216,245,245',
  },
  lagoon: {
    '0': '0,26,45',
    '5': '0,47,75',
    '10': '0,61,97',
    '20': '0,77,118',
    '30': '3,102,150',
    '40': '10,119,167',
    '50': '22,153,202',
    '60': '43,165,206',
    '70': '88,189,222',
    '80': '135,204,227',
    '90': '174,221,236',
    '100': '216,238,246',
  },
  ocean: {
    '0': '8,21,54',
    '5': '6,39,85',
    '10': '7,51,104',
    '20': '11,67,121',
    '30': '19,87,149',
    '40': '30,100,165',
    '50': '48,126,192',
    '60': '68,141,204',
    '70': '99,165,219',
    '80': '136,187,226',
    '90': '176,211,237',
    '100': '219,235,246',
  },
  indigo: {
    '0': '4,11,61',
    '5': '10,22,90',
    '10': '18,32,108',
    '20': '25,41,127',
    '30': '38,59,156',
    '40': '51,73,171',
    '50': '77,101,197',
    '60': '101,122,206',
    '70': '137,155,220',
    '80': '171,183,225',
    '90': '199,206,235',
    '100': '228,232,244',
  },
  aubergine: {
    '0': '32,2,33',
    '5': '48,12,49',
    '10': '67,19,73',
    '20': '95,37,101',
    '30': '125,57,134',
    '40': '150,82,162',
    '50': '178,110,195',
    '60': '188,128,206',
    '70': '207,161,222',
    '80': '216,186,225',
    '90': '227,206,235',
    '100': '239,225,245',
  },
  sangria: {
    '0': '50,0,21',
    '5': '68,11,36',
    '10': '89,24,54',
    '20': '107,31,66',
    '30': '142,51,94',
    '40': '152,64,104',
    '50': '182,96,135',
    '60': '194,120,153',
    '70': '212,153,180',
    '80': '220,178,197',
    '90': '233,202,216',
    '100': '246,228,235',
  },
  flamingo: {
    '0': '48,0,5',
    '5': '83,2,15',
    '10': '107,5,24',
    '20': '142,11,42',
    '30': '180,21,65',
    '40': '211,48,93',
    '50': '217,76,117',
    '60': '222,103,138',
    '70': '230,139,167',
    '80': '230,167,186',
    '90': '238,193,207',
    '100': '247,220,228',
  },
  rose: {
    '0': '48,0,0',
    '5': '82,5,7',
    '10': '108,17,20',
    '20': '138,26,31',
    '30': '175,48,54',
    '40': '195,67,74',
    '50': '217,99,107',
    '60': '217,126,133',
    '70': '230,155,161',
    '80': '230,178,182',
    '90': '238,199,202',
    '100': '247,220,222',
  },
  horchata: {
    '0': '42,23,7',
    '5': '56,32,10',
    '10': '72,42,15',
    '20': '84,50,19',
    '30': '107,68,30',
    '40': '121,81,41',
    '50': '148,106,62',
    '60': '163,125,84',
    '70': '186,155,119',
    '80': '202,180,155',
    '90': '219,203,185',
    '100': '235,227,217',
  },
} as const satisfies Record<string, Record<RampStep, string>>;

type PaletteName = keyof typeof COLOR_RAMPS;

const LIGHT_SEMANTIC_PALETTE = {
  red: 'oklch(63.7% 0.237 25.331)',
  orange: 'oklch(70.5% 0.213 47.604)',
  amber: 'oklch(76.9% 0.188 70.08)',
  yellow: 'oklch(79.5% 0.184 86.047)',
  lime: 'oklch(76.8% 0.233 130.85)',
  green: 'oklch(72.3% 0.219 149.579)',
  teal: 'oklch(71.05% 0.1276 181.6)',
  cyan: 'oklch(79.06% 0.1438 215.2)',
  blue: 'oklch(62.3% 0.214 259.815)',
  violet: 'oklch(60.6% 0.25 292.717)',
  purple: 'oklch(62.7% 0.265 303.9)',
  pink: 'oklch(65.6% 0.241 354.308)',
} as const;

const DARK_SEMANTIC_PALETTE = {
  red: 'oklch(0.75 0.2 25.331deg)',
  orange: 'oklch(0.75 0.2 47.604deg)',
  amber: 'oklch(0.75 0.2 70.08deg)',
  yellow: 'oklch(0.75 0.2 86.047deg)',
  lime: 'oklch(0.75 0.2 130.85deg)',
  green: 'oklch(0.75 0.2 149.579deg)',
  teal: 'oklch(0.75 0.2 182.503deg)',
  cyan: 'oklch(0.75 0.2 215.221deg)',
  blue: 'oklch(0.75 0.2 259.815deg)',
  violet: 'oklch(0.75 0.2 292.717deg)',
  purple: 'oklch(0.75 0.2 303.9deg)',
  pink: 'oklch(0.75 0.2 354.308deg)',
} as const;

const ROX_PALETTE_DEFINITIONS: readonly RoxPaletteDefinition[] = [
  // Monochrome (8)
  {
    id: 'plum',
    name: 'Слива',
    collection: 'monochrome',
    brightness: 6,
    inverted: true,
    colors: {
      primary: { palette: 'aubergine' },
      highlight1: { palette: 'aubergine' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'tangerine',
    name: 'Мандарин',
    collection: 'monochrome',
    brightness: 4,
    inverted: false,
    colors: {
      primary: { palette: 'tangerine' },
      highlight1: { palette: 'tangerine' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'saffron',
    name: 'Шафран',
    collection: 'monochrome',
    brightness: 2,
    inverted: false,
    colors: {
      primary: { palette: 'sunflower' },
      highlight1: { palette: 'sunflower' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'jade',
    name: 'Нефрит',
    collection: 'monochrome',
    brightness: 4,
    inverted: false,
    colors: {
      primary: { palette: 'jade' },
      highlight1: { palette: 'jade' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'lagoon',
    name: 'Лагуна',
    collection: 'monochrome',
    brightness: 5,
    inverted: true,
    colors: {
      primary: { palette: 'lagoon' },
      highlight1: { palette: 'lagoon' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'flamingo',
    name: 'Фламинго',
    collection: 'monochrome',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'flamingo' },
      highlight1: { palette: 'flamingo' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'graphite',
    name: 'Графит',
    collection: 'monochrome',
    brightness: 2,
    inverted: false,
    colors: {
      primary: { palette: 'gray' },
      highlight1: { palette: 'gray' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'indigo',
    name: 'Индиго',
    collection: 'monochrome',
    brightness: 6,
    inverted: true,
    colors: {
      primary: { palette: 'indigo' },
      highlight1: { palette: 'indigo' },
      highlight2: { palette: 'jade' },
    },
  },

  // Accessibility (2)
  {
    id: 'contrast-blue-yellow',
    name: 'Контраст · Синий-Жёлтый',
    collection: 'accessibility',
    brightness: 6,
    inverted: true,
    colors: {
      primary: { palette: 'aubergine', custom: '#000000' },
      highlight1: { palette: 'jade', custom: '#F8F8F8' },
      highlight2: { palette: 'jade', custom: '#20A271' },
    },
  },
  {
    id: 'contrast-blue-orange',
    name: 'Контраст · Синий-Оранжевый',
    collection: 'accessibility',
    brightness: 6,
    inverted: true,
    colors: {
      primary: { palette: 'aubergine', custom: '#2D0033' },
      highlight1: { palette: 'grass', custom: '#F9EDFF' },
      highlight2: { palette: 'grass', custom: '#20A271' },
    },
  },

  // Signature (12)
  {
    id: 'raspberry-velvet',
    name: 'Малиновый бархат',
    collection: 'signature',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'aubergine' },
      highlight1: { palette: 'flamingo' },
      highlight2: { palette: 'aubergine' },
    },
  },
  {
    id: 'obsidian',
    name: 'Обсидиан',
    collection: 'signature',
    brightness: 4,
    inverted: true,
    colors: {
      primary: { palette: 'gray' },
      highlight1: { palette: 'indigo' },
      highlight2: { palette: 'indigo' },
    },
  },
  {
    id: 'tropic',
    name: 'Тропик',
    collection: 'signature',
    brightness: 3,
    inverted: true,
    colors: {
      primary: { palette: 'sangria' },
      highlight1: { palette: 'honeycomb' },
      highlight2: { palette: 'sunflower' },
    },
  },
  {
    id: 'mint-chocolate',
    name: 'Мята и шоколад',
    collection: 'signature',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'cilantro' },
      highlight1: { palette: 'indigo' },
      highlight2: { palette: 'indigo' },
    },
  },
  {
    id: 'berry-mix',
    name: 'Ягодный микс',
    collection: 'signature',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'horchata' },
      highlight1: { palette: 'sangria' },
      highlight2: { palette: 'sangria' },
    },
  },
  {
    id: 'aurora',
    name: 'Северное сияние',
    collection: 'signature',
    brightness: 4,
    inverted: true,
    colors: {
      primary: { palette: 'jade' },
      highlight1: { palette: 'aquarium' },
      highlight2: { palette: 'jade' },
    },
  },
  {
    id: 'pine-forest',
    name: 'Хвойный лес',
    collection: 'signature',
    brightness: 4,
    inverted: false,
    colors: {
      primary: { palette: 'grass' },
      highlight1: { palette: 'horchata' },
      highlight2: { palette: 'sunflower' },
    },
  },
  {
    id: 'coral-reef',
    name: 'Коралловый риф',
    collection: 'signature',
    brightness: 3,
    inverted: true,
    colors: {
      primary: { palette: 'flamingo' },
      highlight1: { palette: 'lagoon' },
      highlight2: { palette: 'mojito' },
    },
  },
  {
    id: 'sea-glass',
    name: 'Морское стекло',
    collection: 'signature',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'aquarium' },
      highlight1: { palette: 'aubergine' },
      highlight2: { palette: 'aquarium' },
    },
  },
  {
    id: 'lime',
    name: 'Лайм',
    collection: 'signature',
    brightness: 4,
    inverted: false,
    colors: {
      primary: { palette: 'sunflower' },
      highlight1: { palette: 'cilantro' },
      highlight2: { palette: 'aubergine' },
    },
  },
  {
    id: 'autumn-maple',
    name: 'Осенний клён',
    collection: 'signature',
    brightness: 4,
    inverted: true,
    colors: {
      primary: { palette: 'horchata' },
      highlight1: { palette: 'sunflower' },
      highlight2: { palette: 'tangerine' },
    },
  },
  {
    id: 'sunrise',
    name: 'Рассвет',
    collection: 'signature',
    brightness: 2,
    inverted: false,
    colors: {
      primary: { palette: 'tangerine' },
      highlight1: { palette: 'flamingo' },
      highlight2: { palette: 'campfire' },
    },
  },

  // Classic (6)
  {
    id: 'cocoa-mint',
    name: 'Какао и мята',
    collection: 'classic',
    brightness: 5,
    inverted: true,
    colors: {
      primary: { palette: 'horchata' },
      highlight1: { palette: 'jade' },
      highlight2: { palette: 'gray' },
    },
  },
  {
    id: 'typography',
    name: 'Типографика',
    collection: 'classic',
    brightness: 3,
    inverted: false,
    colors: {
      primary: { palette: 'lagoon' },
      highlight1: { palette: 'flamingo' },
      highlight2: { palette: 'sunflower' },
    },
  },
  {
    id: 'tweed',
    name: 'Твид',
    collection: 'classic',
    brightness: 6,
    inverted: true,
    colors: {
      primary: { palette: 'lagoon' },
      highlight1: { palette: 'sunflower' },
      highlight2: { palette: 'cilantro' },
    },
  },
  {
    id: 'snow',
    name: 'Снег',
    collection: 'classic',
    brightness: 1,
    inverted: false,
    colors: {
      primary: { palette: 'gray' },
      highlight1: { palette: 'lagoon' },
      highlight2: { palette: 'cilantro' },
    },
  },
  {
    id: 'deep-ocean',
    name: 'Глубокий океан',
    collection: 'classic',
    brightness: 5,
    inverted: false,
    colors: {
      primary: { palette: 'ocean' },
      highlight1: { palette: 'ocean' },
      highlight2: { palette: 'cilantro' },
    },
  },
  {
    id: 'caramel',
    name: 'Карамель',
    collection: 'classic',
    brightness: 2,
    inverted: false,
    colors: {
      primary: { palette: 'tomato' },
      highlight1: { palette: 'tomato' },
      highlight2: { palette: 'horchata' },
    },
  },
];

const COLLECTION_HEADERS: readonly Omit<
  RoxThemeCollectionMeta,
  'themeIds' | 'themes'
>[] = [
  {
    id: 'monochrome',
    label: 'Монохром и оттенки',
    description:
      'Спокойные однотонные палитры с мягким тонированием поверхностей',
  },
  {
    id: 'accessibility',
    label: 'Высокая различимость',
    description:
      'Контрастные пары цветов, адаптированные под особенности зрения',
  },
  {
    id: 'signature',
    label: 'Авторские',
    description: 'Выразительные сочетания из коллекции Rox',
  },
  {
    id: 'classic',
    label: 'Студийная классика',
    description: 'Сбалансированные повседневные темы для долгой работы',
  },
];

function parseRgb(input: string): RgbTuple {
  const trimmed = input.trim();
  if (trimmed.startsWith('#')) {
    const hex = trimmed.slice(1, 7);
    return [
      Number.parseInt(hex.slice(0, 2), 16),
      Number.parseInt(hex.slice(2, 4), 16),
      Number.parseInt(hex.slice(4, 6), 16),
    ];
  }
  const parts = trimmed
    .split(',')
    .map((part) => Number.parseInt(part.trim(), 10));
  return [parts[0] ?? 128, parts[1] ?? 128, parts[2] ?? 128];
}

function toHex([r, g, b]: RgbTuple): string {
  return `#${[r, g, b]
    .map((channel) =>
      Math.max(0, Math.min(255, Math.round(channel)))
        .toString(16)
        .padStart(2, '0')
    )
    .join('')
    .toUpperCase()}`;
}

function mixHex(first: string, second: string, ratio: number): string {
  const a = parseRgb(first);
  const b = parseRgb(second);
  return toHex([
    a[0] + (b[0] - a[0]) * ratio,
    a[1] + (b[1] - a[1]) * ratio,
    a[2] + (b[2] - a[2]) * ratio,
  ]);
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = parseRgb(hex).map((channel) => {
    const normalized = channel / 255;
    return normalized <= 0.03928
      ? normalized / 12.92
      : ((normalized + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(colorA: string, colorB: string): number {
  const l1 = relativeLuminance(colorA);
  const l2 = relativeLuminance(colorB);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

function pickInkOn(background: string): string {
  return contrastRatio(background, '#FFFFFF') >=
    contrastRatio(background, '#141414')
    ? '#FFFFFF'
    : '#141414';
}

function rampShade(palette: PaletteName, step: RampStep): string {
  const ramp = COLOR_RAMPS[palette] ?? COLOR_RAMPS.gray;
  return toHex(parseRgb(ramp[step]));
}

function resolveShade(spec: ColorSpec, step: RampStep): string {
  if (spec.custom) return spec.custom.toUpperCase();
  return rampShade(spec.palette, step);
}

function ensureAccessibleAccent(
  spec: ColorSpec,
  preferredStep: RampStep,
  fallbackStep: RampStep,
  surface: string,
  minContrast: number
): string {
  let candidate = resolveShade(spec, preferredStep);
  if (contrastRatio(candidate, surface) >= minContrast) return candidate;

  candidate = rampShade(spec.palette, fallbackStep);
  if (contrastRatio(candidate, surface) >= minContrast) return candidate;

  const darkFallback = rampShade(spec.palette, '20');
  const lightFallback = rampShade(spec.palette, '80');
  return contrastRatio(darkFallback, surface) >=
    contrastRatio(lightFallback, surface)
    ? darkFallback
    : lightFallback;
}

/** Accent text on the accent tint, held in the range `index.css` sets per mode. */
const chipInk = (accent: string) =>
  `oklch(from ${accent} clamp(var(--chip-ink-min), l, var(--chip-ink-max)) c h)`;

function buildLightTokens(definition: RoxPaletteDefinition): ThemeColorTokens {
  const { primary, highlight1, highlight2 } = definition.colors;
  const darkRail = definition.inverted || definition.brightness >= 5;
  const railBg = darkRail
    ? resolveShade(primary, definition.brightness >= 6 ? '5' : '10')
    : resolveShade(primary, definition.brightness <= 2 ? '90' : '80');

  const rawRailInk = darkRail ? '#FFFFFF' : resolveShade(primary, '5');
  const railInk =
    contrastRatio(rawRailInk, railBg) >= 4.5 ? rawRailInk : pickInkOn(railBg);
  const railInkMuted =
    railInk === '#FFFFFF' ? '#FFFFFFE0' : `${resolveShade(primary, '10')}E0`;

  const railHover = darkRail
    ? mixHex(railBg, '#FFFFFF', 0.12)
    : mixHex(railBg, resolveShade(primary, '20'), 0.12);
  const railPressed = darkRail
    ? mixHex(railBg, '#FFFFFF', 0.2)
    : mixHex(railBg, resolveShade(primary, '20'), 0.2);

  let railActive = darkRail
    ? resolveShade(highlight1, '40')
    : resolveShade(highlight1, '30');
  if (contrastRatio(railActive, railBg) < 1.8) {
    railActive = darkRail
      ? resolveShade(highlight1, '50')
      : resolveShade(highlight1, '20');
  }
  const railActiveInk = pickInkOn(railActive);

  let badgeBg = resolveShade(highlight2, '40');
  if (contrastRatio(badgeBg, '#FFFFFF') < 3.0) {
    badgeBg = resolveShade(highlight2, '30');
  }
  const badgeInk = pickInkOn(badgeBg);

  const tint100 = resolveShade(primary, '100');
  const tint90 = resolveShade(primary, '90');
  const tint70 = resolveShade(primary, '70');

  const panel = mixHex('#FFFFFF', tint100, 0.22);
  const accent = ensureAccessibleAccent(highlight1, '30', '20', panel, 4.0);
  const edge = mixHex('#E4E4E7', tint70, 0.28);
  const edgeMuted = mixHex('#EFEFF2', tint90, 0.35);

  return {
    ...LIGHT_SEMANTIC_PALETTE,
    'surface-0': '#FFFFFF',
    'surface-1': panel,
    'surface-2': '#FFFFFF',
    'surface-3': mixHex('#FFFFFF', tint100, 0.14),
    'surface-4': mixHex('#FFFFFF', tint90, 0.24),
    'content-0': '#171717',
    'content-1': '#2E2E2E',
    'content-2': '#595959',
    'content-3': '#737373',
    'content-4': '#9CA3AF',
    edge,
    'edge-muted': edgeMuted,
    'edge-frame': edge,
    'edge-button': edgeMuted,
    accent,
    'accent-ink': chipInk(accent),
    'accent-bg': mixHex('#FFFFFF', rampShade(highlight1.palette, '100'), 0.72),
    'accent-hover': mixHex('#FFFFFF', rampShade(highlight1.palette, '90'), 0.7),
    'button-accent-bg': accent,
    'button-accent-ink': pickInkOn(accent),
    surface: 'var(--layer-surface)',
    inset: 'var(--layer-inset)',
    ink: 'var(--color-content-0)',
    'ink-muted': 'var(--color-content-1)',
    'ink-subtle': 'var(--color-content-2)',
    'ink-disabled': 'var(--color-content-3)',
    'ink-placeholder': 'var(--color-content-4)',
    link: accent,
    'link-hover': accent,
    'link-visited': accent,
    page: railBg,
    panel,
    dialog: '#FFFFFF',
    menu: '#FFFFFF',
    tooltip: '#FFFFFF',
    toast: '#FFFFFF',
    input: mixHex('#FFFFFF', tint100, 0.42),
    'input-focus': '#FFFFFF',
    message: panel,
    hover: mixHex('#FFFFFF', tint90, 0.36),
    active: mixHex('#FFFFFF', tint90, 0.62),
    selected: mixHex('#FFFFFF', rampShade(highlight1.palette, '100'), 0.55),
    control: mixHex('#FFFFFF', tint100, 0.42),
    'edge-focus': accent,
    success: 'var(--color-green)',
    warning: 'var(--color-yellow)',
    failure: 'var(--color-red)',
    chrome: mixHex('#FFFFFF', tint100, 0.14),
    'rail-bg': railBg,
    'rail-ink': railInk,
    'rail-ink-muted': railInkMuted,
    'rail-hover': railHover,
    'rail-pressed': railPressed,
    'rail-active': railActive,
    'rail-active-ink': railActiveInk,
    'rail-badge': badgeBg,
    'rail-badge-ink': badgeInk,
    'rail-create-bg': railActive,
    'rail-create-ink': railActiveInk,
    'rail-edge': darkRail
      ? '#FFFFFF26'
      : `${mixHex('#000000', resolveShade(primary, '20'), 0.5)}24`,
  };
}

function buildDarkTokens(definition: RoxPaletteDefinition): ThemeColorTokens {
  const { primary, highlight1, highlight2 } = definition.colors;
  const railBg = mixHex('#0D0E12', resolveShade(primary, '10'), 0.58);
  const panel = mixHex('#131419', resolveShade(primary, '5'), 0.35);
  const surfaceBg = mixHex('#191A21', resolveShade(primary, '10'), 0.26);
  const surface0 = mixHex('#21222B', resolveShade(primary, '10'), 0.3);

  let railActive = resolveShade(highlight1, '40');
  if (contrastRatio(railActive, railBg) < 2.2) {
    railActive = resolveShade(highlight1, '50');
  }
  const railActiveInk = pickInkOn(railActive);

  const accent = ensureAccessibleAccent(highlight1, '60', '70', surfaceBg, 4.5);

  let badgeBg = resolveShade(highlight2, '50');
  if (contrastRatio(badgeBg, railBg) < 3.0) {
    badgeBg = resolveShade(highlight2, '60');
  }
  const badgeInk = pickInkOn(badgeBg);

  const edge = mixHex('#2E303D', resolveShade(primary, '30'), 0.28);
  const edgeMuted = mixHex('#23242F', resolveShade(primary, '20'), 0.24);
  const control = mixHex('#22232D', resolveShade(primary, '20'), 0.24);

  return {
    ...DARK_SEMANTIC_PALETTE,
    'surface-0': surface0,
    'surface-1': panel,
    'surface-2': surfaceBg,
    'surface-3': control,
    'surface-4': edge,
    'content-0': '#F4F4F6',
    'content-1': '#D4D4DB',
    'content-2': '#A3A3B0',
    'content-3': '#7B7B8A',
    'content-4': '#5E5E6C',
    edge,
    'edge-muted': edgeMuted,
    'edge-frame': edge,
    'edge-button': edgeMuted,
    accent,
    'accent-ink': chipInk(accent),
    'accent-bg': mixHex(surfaceBg, rampShade(highlight1.palette, '40'), 0.22),
    'accent-hover': mixHex(
      surfaceBg,
      rampShade(highlight1.palette, '50'),
      0.34
    ),
    'button-accent-bg': railActive,
    'button-accent-ink': railActiveInk,
    surface: 'var(--layer-surface)',
    inset: 'var(--layer-inset)',
    ink: 'var(--color-content-0)',
    'ink-muted': 'var(--color-content-1)',
    'ink-subtle': 'var(--color-content-2)',
    'ink-disabled': 'var(--color-content-3)',
    'ink-placeholder': 'var(--color-content-4)',
    link: accent,
    'link-hover': accent,
    'link-visited': accent,
    page: railBg,
    panel,
    dialog: surfaceBg,
    menu: surfaceBg,
    tooltip: surfaceBg,
    toast: surfaceBg,
    input: control,
    'input-focus': surfaceBg,
    message: surfaceBg,
    hover: mixHex('#262733', resolveShade(primary, '20'), 0.26),
    active: mixHex('#2F303F', resolveShade(primary, '30'), 0.3),
    selected: mixHex(surfaceBg, rampShade(highlight1.palette, '40'), 0.28),
    control,
    'edge-focus': accent,
    success: 'var(--color-green)',
    warning: 'var(--color-amber)',
    failure: 'var(--color-red)',
    chrome: surface0,
    'rail-bg': railBg,
    'rail-ink': '#F4F4F6',
    'rail-ink-muted': '#F4F4F6A0',
    'rail-hover': '#FFFFFF16',
    'rail-pressed': '#FFFFFF24',
    'rail-active': railActive,
    'rail-active-ink': railActiveInk,
    'rail-badge': badgeBg,
    'rail-badge-ink': badgeInk,
    'rail-create-bg': railActive,
    'rail-create-ink': railActiveInk,
    'rail-edge': '#FFFFFF20',
  };
}

function buildRoxTheme(
  definition: RoxPaletteDefinition,
  mode: ThemeColorMode
): ThemeV3 {
  const modeLabel = mode === 'light' ? 'Светлая' : 'Тёмная';
  return {
    id: `rox-${definition.id}-${mode}`,
    name: `${definition.name} · ${modeLabel}`,
    version: 3,
    mode,
    collection: definition.collection,
    colorTokens:
      mode === 'light'
        ? buildLightTokens(definition)
        : buildDarkTokens(definition),
  };
}

export const ROX_EXTENDED_THEMES: ThemeV3[] = ROX_PALETTE_DEFINITIONS.flatMap(
  (definition) => [
    buildRoxTheme(definition, 'light'),
    buildRoxTheme(definition, 'dark'),
  ]
);

export const ROX_THEME_COLLECTIONS: RoxThemeCollectionMeta[] =
  COLLECTION_HEADERS.map((header) => {
    const definitions = ROX_PALETTE_DEFINITIONS.filter(
      (def) => def.collection === header.id
    );
    const themeIds = definitions.flatMap((def) => [
      `rox-${def.id}-light`,
      `rox-${def.id}-dark`,
    ]);
    const themes = ROX_EXTENDED_THEMES.filter(
      (theme) => theme.collection === header.id
    );
    return {
      ...header,
      themeIds,
      themes,
    };
  });

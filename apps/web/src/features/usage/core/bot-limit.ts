/** What an account's bots spent today of the limit they share. */
export type BotsToday = {
  limitMicros: number;
  spentMicros: number;
  remainingMicros: number;
  resetsAt: string;
  /** The zone the person keeps time in, else the device's. */
  timeZone: string;
};

/** The server counts AI cost in micro-dollars, whole numbers throughout. */
const MICROS = 1_000_000;

const CENT_MICROS = MICROS / 100;

/** The largest limit or cap the server takes: a million dollars. */
const MOST_DOLLARS = 1_000_000;

/** An amount as `locale` writes dollars. Something under a cent never reads as
 *  nothing. */
export function formatMicros(micros: number, locale: string): string {
  const format = new Intl.NumberFormat(locale, {
    style: 'currency',
    currency: 'USD',
    currencyDisplay: 'narrowSymbol',
  });
  if (micros > 0 && micros < CENT_MICROS) return `< ${format.format(0.01)}`;
  return format.format(micros / MICROS);
}

/** An amount as a person edits it, without a currency sign. */
export function microsToInput(micros: number | null | undefined): string {
  return micros == null ? '' : String(micros / MICROS);
}

/** What was typed, in micro-dollars: null for an empty field, undefined for
 *  something that is no amount. */
export function parseDollars(text: string): number | null | undefined {
  const typed = text.replace(/[\s$]/g, '').replace(',', '.');
  if (!typed) return null;
  if (!/^(\d+(\.\d*)?|\.\d+)$/.test(typed)) return undefined;
  const dollars = Number(typed);
  return dollars <= MOST_DOLLARS ? Math.round(dollars * MICROS) : undefined;
}

/** When the daily limit starts again, by the clock of `zone`. */
export function formatReset(
  resetsAt: string,
  zone: string,
  locale: string
): string {
  return new Intl.DateTimeFormat(locale, {
    timeZone: zone,
    month: 'long',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  }).format(new Date(resetsAt));
}

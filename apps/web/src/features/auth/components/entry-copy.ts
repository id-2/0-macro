import { interfaceLanguage } from '@app/lib/i18n';

/**
 * Single source of truth for sign-in screen copy (R-03, R-04, R-06, R-07, R-11).
 * Russian by default; English when the interface language is English.
 * The canonical tagline stays exact English in every locale (R-04).
 */
export type EntryCopy = {
  readonly welcome: (name: string) => string;
  readonly tagline: typeof CANONICAL_TAGLINE;
  readonly agentTitle: string;
  readonly agentSubtitle: string;
  readonly continueEmail: string;
  readonly continueApple: string;
  readonly passwordPlaceholder: string;
  readonly continue: string;
  readonly back: string;
};

export const CANONICAL_TAGLINE =
  'One workspace - for you, agents and teams. AI-native and 2027-ready. Engineered for speed and security in Rust. Open source & free.' as const;

const ru: EntryCopy = {
  welcome: (name) => `Добро пожаловать в ${name}`,
  tagline: CANONICAL_TAGLINE,
  agentTitle: 'Регистрация агента',
  agentSubtitle:
    'Используйте свою электронную почту. Далее вы получите токен SDK.',
  continueEmail: 'Продолжить с почтой',
  continueApple: 'Продолжить с Apple',
  passwordPlaceholder: 'Пароль',
  continue: 'Продолжить',
  back: 'Назад ко входу',
};

const en: EntryCopy = {
  welcome: (name) => `Welcome to ${name}`,
  tagline: CANONICAL_TAGLINE,
  agentTitle: 'Sign up as an agent',
  agentSubtitle: 'Use your email address. You get an SDK token next.',
  continueEmail: 'Continue with email',
  continueApple: 'Continue with Apple',
  passwordPlaceholder: 'Password',
  continue: 'Continue',
  back: 'Back to sign in',
};

export function entryCopy(): EntryCopy {
  return interfaceLanguage() === 'en' ? en : ru;
}

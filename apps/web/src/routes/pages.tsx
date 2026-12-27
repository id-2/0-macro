import { Login } from '@app/features/auth/auth';
import { makeEmailAuthComponents } from '@app/features/auth/EmailAuth';
import { LicenseView } from '@app/features/auth/views/license-page';
import { MobileAuthWelcome } from '@app/features/mobile-onboarding/MobileAuthWelcome';
import { MobileOnboarding } from '@app/features/mobile-onboarding/MobileOnboarding';
import { Onboarding } from '@app/features/onboarding/onboarding';
import {
  BookingReceiptPage,
  PublicBookingPage,
} from '@app/features/scheduling/public-booking';
import { useRouteParams } from '@app/lib/split-router';
import { publishLoginSuccess } from '@core/auth/login-events';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { lazy } from '@core/util/lazy';
import { isTauri } from '@core/util/platform';
import { useNavigate } from '@solidjs/router';
import { Button } from '@ui';
import { onCleanup, onMount } from 'solid-js';
import { BlockObjectRoute } from './BlockObjectRoute';
import {
  blockObjectRoute,
  bookingReceiptRoute,
  calendarShareAcceptRoute,
  EMAIL_SIGNUP_CALLBACK_PATH,
  formRespondRoute,
  INBOX_LINK_CALLBACK_PATH,
  publicBookingRoute,
  publicCalendarRoute,
  taskSlugRoute,
} from './routes';
import { TaskRoute } from './TaskRoute';

export const { EmailCallback, EmailLinkCallback } = makeEmailAuthComponents({
  callbackPath: EMAIL_SIGNUP_CALLBACK_PATH,
  linkCallbackPath: INBOX_LINK_CALLBACK_PATH,
  successPath: '/',
});

/** Keep signed-out web entry on a single clean root URL (`https://app.rox.one/`). */
function useCanonicalRootEntryUrl() {
  onMount(() => {
    if (isTauri() || isNativeMobilePlatform()) return;
    const { pathname, search, hash } = window.location;
    const params = new URLSearchParams(search);
    if (params.has('redirect') || params.has('token')) return;
    if (/^\/app\/?(welcome|login|signup)?\/?$/i.test(pathname)) {
      window.history.replaceState(
        window.history.state,
        '',
        `/${search}${hash}`
      );
    }
  });
}

export function LoginPage() {
  useCanonicalRootEntryUrl();
  return <Login />;
}

export function SignupPage() {
  useCanonicalRootEntryUrl();
  return <Login signupMode />;
}

/** The retired phone email capture forwards to signup, keeping attribution. */
export function MobileEmailSignupRedirect() {
  const navigate = useNavigate();
  onMount(() => {
    navigate(`/signup${window.location.search}`, { replace: true });
  });
  return null;
}

export function WelcomePage() {
  useCanonicalRootEntryUrl();
  return isNativeMobilePlatform() ? <MobileAuthWelcome /> : <Login />;
}

export function LicensePage() {
  return <LicenseView />;
}

export function OnboardingPage() {
  return isNativeMobilePlatform() ? <MobileOnboarding /> : <Onboarding />;
}

export function LoginPopupSuccess() {
  onMount(() => {
    publishLoginSuccess();
    window.close();
  });

  onCleanup(() => {
    window.close();
  });

  return (
    <div class="h-full overflow-y-hidden">
      <div class="relative flex flex-row items-center pt-4 h-full">
        <Button
          variant="secondary"
          onClick={() => {
            publishLoginSuccess();
            window.close();
          }}
        >
          Close
        </Button>
      </div>
    </div>
  );
}

/** GitHub's connect step; its code loads only when someone connects GitHub. */
const GithubConnectPage = lazy(async () => ({
  default: (
    await import('@app/features/settings/connections/github-connect-page')
  ).GithubConnectPage,
}));

export function GithubConnectRoutePage() {
  return <GithubConnectPage />;
}

/** The connector service's consent return; its code loads only there. */
const ConnectorCallbackPage = lazy(async () => ({
  default: (
    await import('@app/features/settings/connections/connector-callback-page')
  ).ConnectorCallbackPage,
}));

export function ConnectorCallbackRoutePage() {
  return <ConnectorCallbackPage />;
}

export function TaskSlugPage() {
  const params = useRouteParams(taskSlugRoute);
  return <TaskRoute taskSlug={params.taskSlug} />;
}

export function BlockObjectPage() {
  const params = useRouteParams(blockObjectRoute);
  return <BlockObjectRoute objectId={params.objectId} />;
}

export function PublicBookingRoutePage() {
  const params = useRouteParams(publicBookingRoute);
  return <PublicBookingPage profile={params.profile} slug={params.slug} />;
}

/** Forms code loads only when someone opens a respond link. */
const FormRespondPage = lazy(async () => ({
  default: (await import('@app/features/block-form/form-respond-page'))
    .FormRespondPage,
}));

export function FormRespondRoutePage() {
  const params = useRouteParams(formRespondRoute);
  return <FormRespondPage formId={params.formId} />;
}

export function BookingReceiptRoutePage() {
  const params = useRouteParams(bookingReceiptRoute);
  return <BookingReceiptPage id={params.id} />;
}

const PublicCalendarPage = lazy(async () => ({
  default: (await import('@app/features/calendar-sharing/PublicCalendarPage'))
    .PublicCalendarPage,
}));

export function PublicCalendarRoutePage() {
  const params = useRouteParams(publicCalendarRoute);
  return <PublicCalendarPage token={params.token} />;
}

const CalendarShareAcceptPage = lazy(async () => ({
  default: (
    await import('@app/features/calendar-sharing/CalendarShareAcceptPage')
  ).CalendarShareAcceptPage,
}));

export function CalendarShareAcceptRoutePage() {
  const params = useRouteParams(calendarShareAcceptRoute);
  return <CalendarShareAcceptPage token={params.token} />;
}

import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  type BookingAccount,
  bookingAccountIssue,
  bookingAccountLabel,
} from './booking-account';

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

const PERSONAL: BookingAccount = {
  emailLinkId: 'personal',
  emailAddress: 'alex@example.com',
  primary: true,
  needsReconnect: false,
  videoMeetings: true,
};
const WORK: BookingAccount = {
  emailLinkId: 'work',
  emailAddress: 'alex@work.example',
  primary: false,
  needsReconnect: false,
  videoMeetings: false,
};

describe('booking accounts', () => {
  it('shows the primary account until a link names another', () => {
    expect(bookingAccountLabel({ emailLinkId: null }, [PERSONAL, WORK])).toBe(
      'alex@example.com'
    );
    expect(bookingAccountLabel({ emailLinkId: 'work' }, [PERSONAL, WORK])).toBe(
      'alex@work.example'
    );
    expect(bookingAccountLabel({ emailLinkId: null }, [PERSONAL])).toBe(
      undefined
    );
    // The primary inbox lists no bookable calendar: the other account is
    // still offered, beside the link's current primary choice.
    expect(bookingAccountLabel({ emailLinkId: null }, [WORK])).toBe(
      'Primary account'
    );
  });

  it('refuses an account that is gone, but not while accounts load', () => {
    const removed = { emailLinkId: 'removed', googleMeet: false };
    expect(bookingAccountIssue(removed, [PERSONAL, WORK])).toMatch(
      'no longer connected'
    );
    expect(bookingAccountLabel(removed, [PERSONAL, WORK])).toBe(
      'Disconnected account'
    );
    expect(bookingAccountIssue(removed, [])).toBe(undefined);
  });

  it('refuses a video meeting on an account that cannot add one', () => {
    expect(
      bookingAccountIssue({ emailLinkId: 'work', googleMeet: true }, [
        PERSONAL,
        WORK,
      ])
    ).toMatch("can't add video meetings");
    expect(
      bookingAccountIssue({ emailLinkId: 'work', googleMeet: false }, [
        PERSONAL,
        WORK,
      ])
    ).toBe(undefined);
  });

  it('refuses a video meeting on a primary built-in Rox account without video support', () => {
    const roxPrimary: BookingAccount = {
      emailLinkId: 'rox-personal',
      emailAddress: 'alex@rox.one',
      primary: true,
      needsReconnect: false,
      videoMeetings: false,
    };
    expect(
      bookingAccountIssue({ emailLinkId: null, googleMeet: true }, [roxPrimary])
    ).toMatch("can't add video meetings");
    expect(
      bookingAccountIssue({ emailLinkId: null, googleMeet: false }, [
        roxPrimary,
      ])
    ).toBe(undefined);
  });
});

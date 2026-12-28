import { OPEN } from '@core/constant/availability';
import { expect, it } from 'vitest';
import { storeListingUrl } from './native-update-link';

it.each(['ios', 'android'] as const)(
  'has a listing for %s exactly when the switch opens it',
  (platform) => {
    // Opening a phone app without its address here would leave it hidden.
    expect(storeListingUrl(platform) !== undefined).toBe(
      OPEN.phoneApps.includes(platform)
    );
  }
);

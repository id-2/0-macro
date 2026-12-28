import { thrownResultErrorHasCode } from '@core/util/result';
import { CombinedError } from '@urql/core';
import type { BriefSourceStatus } from '../core/brief';

const REFUSALS = ['FORBIDDEN', 'UNAUTHORIZED'];
const REFUSED_STATUSES = [401, 403];

const isRefusal = (error: unknown): boolean =>
  REFUSALS.some(
    (code) =>
      thrownResultErrorHasCode(error, code) ||
      (error instanceof CombinedError &&
        error.graphQLErrors.some(({ extensions }) => extensions.code === code))
  ) ||
  (error instanceof CombinedError &&
    REFUSED_STATUSES.includes(error.response?.status));

/** A source the person may not read is not one that failed. */
export const failedStatus = (error: unknown): BriefSourceStatus =>
  isRefusal(error) ? 'no_access' : 'error';

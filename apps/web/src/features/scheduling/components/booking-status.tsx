import { t } from '@app/lib/i18n';
import { propertyPillClasses } from '@property/extractors/property-pill-classes';
import { Badge } from '@ui';
import { bookingAbandoned, bookingIsPast } from '../core/booking-list';
import type { Booking } from '../core/types';

export function BookingStatus(props: { booking: Booking; class?: string }) {
  const label = () => {
    if (props.booking.status === 'pending')
      return t('scheduling.statusUnconfirmed');
    if (bookingAbandoned(props.booking))
      return t('scheduling.statusNotOnCalendar');
    if (props.booking.status === 'failed')
      return t('scheduling.statusSyncFailed');
    if (props.booking.status === 'processing')
      return t('scheduling.statusSyncing');
    if (props.booking.status === 'cancelled')
      return t('scheduling.statusCancelled');
    if (props.booking.attendance === 'guestNoShow')
      return t('scheduling.statusGuestNoShow');
    if (props.booking.attendance === 'hostNoShow')
      return t('scheduling.statusHostNoShow');
    if (props.booking.attendance === 'attended')
      return t('scheduling.statusAttended');
    return bookingIsPast(props.booking, Date.now())
      ? t('scheduling.statusEnded')
      : t('scheduling.statusConfirmed');
  };
  return (
    <Badge
      variant="outline"
      size="md"
      class={propertyPillClasses({
        variant: 'outline',
        size: 'md',
        readOnly: true,
        class: props.class,
      })}
      classList={{
        'text-success':
          props.booking.status === 'confirmed' &&
          (props.booking.attendance === 'attended' ||
            !bookingIsPast(props.booking, Date.now())),
        'text-warning':
          props.booking.status === 'pending' ||
          props.booking.status === 'processing',
        'text-failure':
          props.booking.status !== 'cancelled' &&
          (props.booking.status === 'failed' ||
            props.booking.attendance === 'guestNoShow' ||
            props.booking.attendance === 'hostNoShow'),
      }}
    >
      <span
        aria-hidden="true"
        class="size-1.5 shrink-0 rounded-full bg-current"
      />
      <span class="min-w-0 break-words">{label()}</span>
    </Badge>
  );
}

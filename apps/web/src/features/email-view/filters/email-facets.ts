import {
  hasCalendarInviteFilter,
  hasDocumentAttachmentFilter,
  hasImageAttachmentFilter,
  hasPdfAttachmentFilter,
} from '@app/features/next-soup/filters/predicates';
import {
  clause,
  type Facet,
  type FacetOption,
  TAG_FACET_ID,
  type TagFacetContext,
  tagFacetOption,
} from '@app/features/soup';
import { type TranslationKey, t } from '@app/lib/i18n';
import type { EntityIconSelector } from '@core/component/EntityIcon';
import type { EmailEntity, EmailFocus, EntityData } from '@entity';
import type { EmailFilterGroupId, EmailFilterOptionId } from '../types';
import { LABEL_FACET_ID, labelFacetOption } from './email-label-facet';

type EmailFilterOption = {
  id: EmailFilterOptionId;
  label: string;
  iconType?: EntityIconSelector;
};

/** Tags are the one facet whose options come from data rather than a list. */
export type EmailFacetContext = TagFacetContext;

type EmailFacetOption = FacetOption<EmailEntity, EmailFacetContext> &
  EmailFilterOption;

function readOption(
  id: EmailFilterOptionId,
  labelKey: TranslationKey,
  seen: boolean
): EmailFacetOption {
  return {
    id,
    get label() {
      return t(labelKey);
    },
    clause: { ef: clause.eq('emailSeen', seen) },
    predicate: (email) => email.isRead === seen,
  };
}

function doneOption(
  id: EmailFilterOptionId,
  labelKey: TranslationKey,
  done: boolean
): EmailFacetOption {
  return {
    id,
    get label() {
      return t(labelKey);
    },
    clause: { ef: clause.eq('emailDone', done) },
    predicate: (email) => email.done === done,
  };
}

/** The server's attachment kind for each attachment filter. */
export const EMAIL_ATTACHMENT_KINDS = {
  'attachment-pdf': 'pdf',
  'attachment-image': 'image',
  'attachment-document': 'document',
} as const;

// Mail's lists send the selected kinds to the server (`email-query.ts`), which
// matches its thread flags. The predicate applies the same MIME prefixes to a
// row's attachments, so it agrees with the flags and only refines lists that
// do not send them (Focus, Reminders, a CRM record's emails).
function attachmentOption(
  id: keyof typeof EMAIL_ATTACHMENT_KINDS,
  labelKey: TranslationKey,
  iconType: EntityIconSelector,
  predicate: (entity: EntityData) => boolean
): EmailFacetOption {
  return {
    id,
    get label() {
      return t(labelKey);
    },
    iconType,
    predicate,
  };
}

const EMAIL_READ_OPTIONS: EmailFacetOption[] = [
  readOption('unread', 'viewMenus.unread', false),
  readOption('read', 'viewMenus.read', true),
];

const EMAIL_DONE_OPTIONS: EmailFacetOption[] = [
  doneOption('not-done', 'viewMenus.notDone', false),
  doneOption('done', 'viewMenus.done', true),
];

const EMAIL_ATTACHMENT_OPTIONS: EmailFacetOption[] = [
  attachmentOption(
    'attachment-pdf',
    'viewMenus.pdfs',
    'pdf',
    hasPdfAttachmentFilter
  ),
  attachmentOption(
    'attachment-image',
    'viewMenus.images',
    'image',
    hasImageAttachmentFilter
  ),
  attachmentOption(
    'attachment-document',
    'viewMenus.documents',
    'files',
    hasDocumentAttachmentFilter
  ),
];

const EMAIL_CALENDAR_OPTIONS: EmailFacetOption[] = [
  {
    id: 'has-calendar-invite',
    get label() {
      return t('emailViews.calendarInvite');
    },
    iconType: 'calendar',
    clause: { ef: clause.eq('emailCalendarOnly', true) },
    predicate: hasCalendarInviteFilter,
  },
];

// Focus rows carry their classification; other rows never match these.
function focusOption(
  id: EmailFilterOptionId,
  labelKey: TranslationKey,
  predicate: (focus: EmailFocus) => boolean
): EmailFacetOption {
  return {
    id,
    get label() {
      return t(labelKey);
    },
    predicate: (email) => email.focus !== undefined && predicate(email.focus),
  };
}

const EMAIL_FOCUS_OPTIONS: EmailFacetOption[] = [
  focusOption(
    'focus-reply-needed',
    'mailView.replyNeeded',
    (focus) => focus.needsReply
  ),
  focusOption(
    'focus-follow-up',
    'mailView.followUp',
    (focus) => focus.needsFollowUp
  ),
];

export const EMAIL_FACETS: Facet<EmailEntity, EmailFacetContext>[] = [
  { id: 'read', mode: 'or', options: EMAIL_READ_OPTIONS },
  { id: 'done', mode: 'or', options: EMAIL_DONE_OPTIONS },
  { id: 'attachments', mode: 'or', options: EMAIL_ATTACHMENT_OPTIONS },
  { id: 'calendar', mode: 'or', options: EMAIL_CALENDAR_OPTIONS },
  { id: 'focus', mode: 'or', options: EMAIL_FOCUS_OPTIONS },
  {
    id: TAG_FACET_ID,
    mode: 'or',
    options: (optionId, context) =>
      tagFacetOption<EmailEntity>(optionId, context),
  },
  {
    id: LABEL_FACET_ID,
    mode: 'or',
    options: (optionId) => labelFacetOption<EmailFacetContext>(optionId),
  },
];

type EmailFilterGroup = {
  id: EmailFilterGroupId;
  label: string;
  selectionMode?: 'single' | 'multiple';
  /** The option that stands for "no selection" in a single-select group. */
  defaultOptionId?: EmailFilterOptionId;
  options: EmailFilterOption[];
};

const toGroupOptions = (options: EmailFacetOption[]) =>
  options.map((option) => ({
    id: option.id,
    get label() {
      return option.label;
    },
    iconType: option.iconType,
  }));

/** The Focus tab's flag menu; shown only there, first. */
export const EMAIL_FOCUS_FILTER_GROUP: EmailFilterGroup = {
  id: 'focus',
  get label() {
    return t('mailView.focus');
  },
  selectionMode: 'single',
  defaultOptionId: 'all',
  options: [
    ...toGroupOptions(EMAIL_FOCUS_OPTIONS),
    {
      id: 'all',
      get label() {
        return t('viewMenus.all');
      },
    },
  ],
};

/** Filter menu layout: the legacy mail filters, split into single-select status groups. */
export const EMAIL_FILTER_GROUPS: EmailFilterGroup[] = [
  {
    id: 'read',
    get label() {
      return t('emailViews.status');
    },
    selectionMode: 'single',
    defaultOptionId: 'all',
    options: [
      ...toGroupOptions(EMAIL_READ_OPTIONS),
      {
        id: 'all',
        get label() {
          return t('viewMenus.all');
        },
      },
    ],
  },
  {
    id: 'done',
    get label() {
      return t('viewMenus.done');
    },
    selectionMode: 'single',
    defaultOptionId: 'all',
    options: [
      ...toGroupOptions(EMAIL_DONE_OPTIONS),
      {
        id: 'all',
        get label() {
          return t('viewMenus.all');
        },
      },
    ],
  },
  // Ticked items must all hold; a view's Starred joins them where it applies.
  {
    id: 'has',
    get label() {
      return t('emailViews.has');
    },
    options: toGroupOptions(EMAIL_CALENDAR_OPTIONS),
  },
  {
    id: 'attachments',
    get label() {
      return t('viewMenus.attachments');
    },
    options: toGroupOptions(EMAIL_ATTACHMENT_OPTIONS),
  },
];

/** The calendar facet's options, which the "Has" group writes. */
export const EMAIL_CALENDAR_OPTION_IDS = EMAIL_CALENDAR_OPTIONS.map(
  ({ id }) => id
);

import { t } from '@app/lib/i18n';
import { Select } from '@ui';
import { match } from 'ts-pattern';
import { useKb } from '../context/KbContext';
import { KB_RECORD_TYPES, type KbRecordType } from '../core/record-type';

type TypeOption = KbRecordType | 'all';

const OPTIONS: TypeOption[] = ['all', ...KB_RECORD_TYPES];

function typeLabel(option: TypeOption): string {
  return match(option)
    .with('all', () => t('kb.typeAll'))
    .with('document', () => t('kb.typeDocument'))
    .with('quote', () => t('kb.typeQuote'))
    .with('pdf', () => t('kb.typePdf'))
    .with('image', () => t('kb.typeImage'))
    .with('web', () => t('kb.typeWeb'))
    .with('email', () => t('kb.typeEmail'))
    .exhaustive();
}

/** Narrows the list to one type of record, in whatever place is open. */
export function KbTypeFilter() {
  const kb = useKb();
  return (
    <Select<TypeOption>
      options={OPTIONS}
      value={kb.recordType() ?? 'all'}
      onChange={(option) =>
        kb.setRecordType(!option || option === 'all' ? undefined : option)
      }
      itemComponent={(props) => (
        <Select.Item
          item={props.item}
          data-testid={`kb-type-${props.item.rawValue}`}
        >
          <Select.ItemLabel>{typeLabel(props.item.rawValue)}</Select.ItemLabel>
          <Select.ItemIndicator />
        </Select.Item>
      )}
    >
      <Select.Trigger
        class="w-auto min-w-32 max-w-48 text-xs"
        aria-label={t('kb.typeFilterLabel')}
        data-testid="kb-type-filter"
      >
        <Select.Value<TypeOption>>
          {(state) => typeLabel(state.selectedOption() ?? 'all')}
        </Select.Value>
        <Select.Icon />
      </Select.Trigger>
      <Select.Content>
        <Select.Listbox />
      </Select.Content>
    </Select>
  );
}

import { t } from '@app/lib/i18n';
import type { Property } from '../types';

/**
 * Get dropdown options for property data types
 * This is the single source of truth for all property type labels
 */
export const getPropertyDataTypeDropdownOptions = () => [
  {
    value: 'string' as const,
    get label() {
      return t('taskProperties.typeInput');
    },
  },
  {
    value: 'number' as const,
    get label() {
      return t('taskProperties.typeInputNumber');
    },
  },
  {
    value: 'boolean' as const,
    get label() {
      return t('taskProperties.typeCheckbox');
    },
  },
  {
    value: 'date' as const,
    get label() {
      return t('taskProperties.typeDate');
    },
  },
  {
    value: 'date_range' as const,
    get label() {
      return t('taskProperties.typeTimeRange');
    },
  },
  {
    value: 'link' as const,
    get label() {
      return t('taskProperties.typeLink');
    },
  },
  {
    value: 'select_string' as const,
    get label() {
      return t('taskProperties.typeOption');
    },
  },
  {
    value: 'select_number' as const,
    get label() {
      return t('taskProperties.typeOptionNumber');
    },
  },
  {
    value: 'entity:USER' as const,
    get label() {
      return t('taskProperties.typeUser');
    },
  },
  {
    value: 'entity:DOCUMENT' as const,
    get label() {
      return t('taskProperties.typeDocument');
    },
  },
  {
    value: 'entity:CHANNEL' as const,
    get label() {
      return t('taskProperties.typeChannel');
    },
  },
  {
    value: 'entity:PROJECT' as const,
    get label() {
      return t('taskProperties.typeProject');
    },
  },
  {
    value: 'entity:CHAT' as const,
    get label() {
      return t('taskProperties.typeChat');
    },
  },
  {
    value: 'entity:TASK' as const,
    get label() {
      return t('taskProperties.typeTask');
    },
  },
  // { value: 'entity:COMPANY' as const, label: 'Company' }, NOT YET IMPLEMENTED
  {
    value: 'entity:THREAD' as const,
    get label() {
      return t('taskProperties.typeEmail');
    },
  },
  {
    value: 'entity:DATABASE_ROW' as const,
    get label() {
      return t('taskProperties.typeDatabaseRow');
    },
  },
  {
    value: 'entity' as const,
    get label() {
      return t('taskProperties.typeAnyEntity');
    },
  },
];

/**
 * Get display name for a property definition's data type
 * Uses the same labels as the property creation dropdown for consistency
 *
 * Handles both backend UPPERCASE and frontend lowercase data_type values
 */
export const getPropertyDefinitionTypeDisplay = (property: {
  dataType: string;
  specificEntityType?: string | null;
  isMultiSelect: boolean;
}): string => {
  if (!property) {
    return 'Unknown';
  }

  // Map from camelCase parameters to snake_case for internal use
  const data_type = property.dataType;
  const specific_entity_type = property.specificEntityType;
  const is_multi_select = property.isMultiSelect;

  if (!data_type || typeof data_type !== 'string') {
    return 'Unknown';
  }

  // Normalize to lowercase for comparison with dropdown options
  const dataTypeLower = data_type.toLowerCase();

  // Get the base label from dropdown options
  const dropdownOptions = getPropertyDataTypeDropdownOptions();
  let display: string;

  if (dataTypeLower === 'entity') {
    // For specific entity types, find the matching dropdown option
    display =
      dropdownOptions.find(
        (opt) => opt.value === `entity:${specific_entity_type}`
      )?.label || `${dataTypeLower[0].toUpperCase() + dataTypeLower.slice(1)}`;
  } else {
    // For other types, find the matching dropdown option
    const option = dropdownOptions.find((opt) => opt.value === dataTypeLower);
    display =
      option?.label ||
      (typeof data_type === 'string'
        ? data_type.replace(/_/g, ' ')
        : 'Unknown');
  }

  // Add multi indicator
  if (['select_string', 'select_number', 'link'].includes(dataTypeLower)) {
    display = `${is_multi_select ? 'Multi' : 'Single'} ${display}`;
  } else if (dataTypeLower === 'entity') {
    display = `${is_multi_select ? 'Multi' : 'Single'}-Select ${display}`;
  }

  return display;
};

/**
 * Get display name for a property's value type
 * For entity types with specificEntityType, returns the specific type (e.g., "User", "Document")
 */
const _getValueTypeDisplay = (
  property: Pick<Property, 'valueType' | 'specificEntityType'>
): string => {
  // For entity types, use the specific entity type if available
  if (property.valueType === 'ENTITY' && property.specificEntityType) {
    // Convert from UPPERCASE to Title Case
    const entityTypeLower = property.specificEntityType.toLowerCase();
    return entityTypeLower.charAt(0).toUpperCase() + entityTypeLower.slice(1);
  }

  switch (property.valueType) {
    case 'STRING':
      return 'Text';
    case 'NUMBER':
      return 'Number';
    case 'DATE':
      return 'Date';
    case 'DATE_RANGE':
      return 'Time range';
    case 'BOOLEAN':
      return 'Boolean';
    case 'ENTITY':
      return 'Entity';
    case 'SELECT_STRING':
      return 'Select (Text)';
    case 'SELECT_NUMBER':
      return 'Select (Number)';
    case 'LINK':
      return 'Link';
    default:
      return property.valueType;
  }
};

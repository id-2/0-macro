import { t } from '@app/lib/i18n';
import MagnifyingGlassIcon from '@icon/system/regular/magnifying-glass.svg';
import { InputGroup, Tabs } from '@ui';
import { categoryLabel } from '../../components/labels';
import type { ExampleCategory } from '../../core/route';
import type { ExamplesScreen } from '../../primitives/examples-screen';

export function ExampleCategoryTabs(props: { screen: ExamplesScreen }) {
  return (
    <Tabs<'all' | ExampleCategory>
      aria-label={t('examples.categoriesLabel')}
      size="md"
      touch="pills"
      wrap
      options={[
        {
          value: 'all',
          label: t('examples.categoryAll'),
          count: props.screen.total(),
        },
        ...props.screen.categories().map(({ category, count }) => ({
          value: category,
          label: categoryLabel(category),
          count,
        })),
      ]}
      value={props.screen.category() ?? 'all'}
      onChange={(value) =>
        props.screen.setCategory(value === 'all' ? undefined : value)
      }
    />
  );
}

export function ExampleSearchField(props: { screen: ExamplesScreen }) {
  return (
    <InputGroup size="md">
      <InputGroup.Addon>
        <MagnifyingGlassIcon />
      </InputGroup.Addon>
      <InputGroup.Input
        type="search"
        value={props.screen.query()}
        placeholder={t('examples.searchPlaceholder')}
        aria-label={t('examples.searchPlaceholder')}
        onInput={(event) => props.screen.setQuery(event.currentTarget.value)}
      />
    </InputGroup>
  );
}

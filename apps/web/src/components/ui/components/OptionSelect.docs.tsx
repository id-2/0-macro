import { defineDoc } from '@app/features/ui-gallery/types';
import KanbanIcon from '@icon/system/regular/kanban.svg';
import ListIcon from '@icon/system/regular/list.svg';
import { createSignal, Show } from 'solid-js';
import { Input } from './Input';
import { OptionSelect, type OptionSelectOption } from './OptionSelect';

const ROLES: OptionSelectOption[] = [
  { value: 'owner', label: 'Owner' },
  { value: 'admin', label: 'Admin' },
  { value: 'member', label: 'Member' },
  { value: 'guest', label: 'Guest', disabled: true },
];

type Layout = 'board' | 'list';

const LAYOUTS: OptionSelectOption<Layout>[] = [
  { value: 'board', label: 'Board' },
  { value: 'list', label: 'List' },
];

// #region demo:field
function FieldDemo() {
  const [role, setRole] = createSignal('member');
  return (
    <div class="flex w-72 items-center gap-2">
      <Input aria-label="Name" value="Sam" class="flex-1" />
      <OptionSelect
        label="Role"
        options={ROLES}
        value={role()}
        onChange={setRole}
        class="flex-1"
      />
    </div>
  );
}
// #endregion

// #region demo:sizes
function SizesDemo() {
  const [role, setRole] = createSignal('member');
  return (
    <div class="flex w-44 flex-col gap-2">
      <OptionSelect
        label="Role, small"
        size="sm"
        options={ROLES}
        value={role()}
        onChange={setRole}
      />
      <OptionSelect
        label="Role, in a row of buttons"
        size="row"
        options={ROLES}
        value={role()}
        onChange={setRole}
      />
      <OptionSelect
        label="Role, medium"
        options={ROLES}
        value={role()}
        onChange={setRole}
      />
    </div>
  );
}
// #endregion

// #region demo:button
function ButtonDemo() {
  const [layout, setLayout] = createSignal<Layout>('board');
  return (
    <OptionSelect
      label="Layout"
      trigger="button"
      options={LAYOUTS}
      value={layout()}
      onChange={setLayout}
      icon={(value) => (
        <Show
          when={value === 'board'}
          fallback={<ListIcon class="size-4 text-ink-muted" />}
        >
          <KanbanIcon class="size-4 text-ink-muted" />
        </Show>
      )}
    />
  );
}
// #endregion

// #region demo:states
function StatesDemo() {
  const [role, setRole] = createSignal<string>();
  return (
    <div class="flex w-44 flex-col gap-2">
      <OptionSelect
        label="Role, nothing chosen"
        placeholder="Mixed"
        options={ROLES}
        value={role()}
        onChange={setRole}
      />
      <OptionSelect
        label="Role, invalid"
        invalid
        options={ROLES}
        value={role()}
        onChange={setRole}
      />
      <OptionSelect
        label="Role, disabled"
        disabled
        options={ROLES}
        value="owner"
        onChange={setRole}
      />
    </div>
  );
}
// #endregion

export default defineDoc({
  name: 'OptionSelect',
  category: 'Inputs',
  description:
    'A button that shows one chosen value and opens the list to change it. It replaces native `<select>` elements and private wrappers over `Select`, so the caret, check mark, keyboard, and touch rows match on every screen.',
  status: 'stable',
  exports: ['OptionSelect'],
  import: "import { OptionSelect } from '@ui';",
  propTypes: ['OptionSelectProps'],
  demos: [
    {
      id: 'field',
      title: 'Form field',
      description:
        'The default look sits among inputs. `label` is the accessible name, read before the chosen option.',
      render: FieldDemo,
    },
    {
      id: 'sizes',
      title: 'Sizes',
      description:
        '`size` takes the height and text size of the `Input` size with the same name.',
      render: SizesDemo,
    },
    {
      id: 'button',
      title: 'Among buttons, with icons',
      description:
        '`trigger="button"` draws a secondary `Button`. `icon` draws each option in the list and the chosen one on the button.',
      render: ButtonDemo,
    },
    {
      id: 'states',
      title: 'Empty, invalid, and disabled',
      description:
        'A value outside the options shows `placeholder`. A disabled select keeps its value visible and does not open.',
      render: StatesDemo,
    },
  ],
});

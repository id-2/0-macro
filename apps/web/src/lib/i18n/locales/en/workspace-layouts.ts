export default {
  // The menu item and command that open the dialog, and its title.
  title: 'Workspace layouts',
  description:
    'Save the open tabs, splits and their sizes under a name, and open them on any of your devices.',
  newName: 'Name for the current layout',
  save: 'Save',
  empty: 'No saved layouts yet.',
  oneTabHere:
    'This window has no tabs, so opening a layout shows its active tab.',
  tabCount: {
    one: '{{count}} tab',
    other: '{{count}} tabs',
  },
  // A saved layout's own menu.
  actions: 'Actions for {{name}}',
  saveOver: 'Replace with current layout',
  savedOver: '{{name}} now has the current layout',
  rename: 'Layout name',
  deleteTitle: 'Delete “{{name}}”?',
  deleteBody:
    'The layout is removed from all your devices. What it opens is not deleted.',
  nameTaken: 'A layout with this name already exists.',
  // The server refused: the name was taken on another device, or 50 are saved.
  conflict:
    'This name is already used, or you have reached the limit of 50 layouts.',
  openRefused: 'The layout was not opened because an open split did not close.',
  loadFailed: 'Unable to load layouts',
  saveFailed: 'Unable to save the layout',
  renameFailed: 'Unable to rename the layout',
  deleteFailed: 'Unable to delete the layout',
  showFailed: 'Unable to show layouts',
};

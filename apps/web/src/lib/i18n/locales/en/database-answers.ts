export default {
  // A saved database query's answer card in a document, and its inline chip.
  databaseAnswer: 'Database answer',
  database: 'Database',
  details: 'Details',
  closeDatabaseAnswer: 'Close database answer',
  answerTitle: 'Answer title',
  doubleClickToRename: 'Double-click to rename',
  // The card's title as a tooltip, when it can be renamed.
  titleDoubleClickToRename: '{{title}} · Double-click to rename',
  resizeDatabaseAnswer: 'Resize database answer',
  // Screen-reader label while the card's answer loads.
  loadingAnswer: 'Loading answer',
  // The chip's value while its answer loads.
  loadingAnswerValue: 'Loading answer…',
  answerUnavailable: 'Answer unavailable',
  recordCount: {
    one: '{{count}} record',
    other: '{{count}} records',
  },

  // The answer itself.
  questionResults: 'Question results',
  partialAnswer:
    'Partial answer: {{tables}} exceeded the data limit. Totals may be incomplete.',
  noMatchingRecords: 'No matching records. Try a broader question.',
  showingFirstResults: 'Showing 100 of {{count}} results',
  viewData: 'View data',
  empty: 'Empty',
  true: 'True',
  false: 'False',
  // A select option deleted since the answer was read.
  unknownOption: 'Unknown option',

  // How many items a cell references, when their names are unknown.
  peopleCount: { one: '{{count}} person', other: '{{count}} people' },
  documentCount: { one: '{{count}} document', other: '{{count}} documents' },
  taskCount: { one: '{{count}} task', other: '{{count}} tasks' },
  channelCount: { one: '{{count}} channel', other: '{{count}} channels' },
  projectCount: { one: '{{count}} project', other: '{{count}} projects' },
  chatCount: { one: '{{count}} chat', other: '{{count}} chats' },
  emailCount: { one: '{{count}} email', other: '{{count}} emails' },
  companyCount: { one: '{{count}} company', other: '{{count}} companies' },
  contactCount: { one: '{{count}} contact', other: '{{count}} contacts' },
  callCount: { one: '{{count}} call', other: '{{count}} calls' },
  eventCount: { one: '{{count}} event', other: '{{count}} events' },
  linkedRecordCount: {
    one: '{{count}} linked record',
    other: '{{count}} linked records',
  },
  itemCount: { one: '{{count}} item', other: '{{count}} items' },

  // Charts.
  chartTitle: '{{values}} by {{label}}',
  chartTitleSplit: '{{values}} by {{label}} and {{split}}',
  chartOther: 'Other',
  chartOtherTip: {
    one: 'Other ({{count}} category)',
    other: 'Other ({{count}} categories)',
  },
  // A crowded column's tip, after the values it lists.
  chartMoreValues: { other: '+{{count}} more' },
  chartOmitted: {
    one: '{{count}} record without a {{column}} isn’t shown.',
    other: '{{count}} records without a {{column}} aren’t shown.',
  },
  chartNeedsColumns: 'A chart needs a label column and a number column.',
  chartNoRecords: 'There are no matching records to chart.',
  chartColumnsUnavailable:
    'This chart’s columns are unavailable. Update the question or view the result table.',
  chartTooManyCategories:
    'This result has more than 20 categories. Choose Bar or ask for fewer groups.',
  chartTooManyPoints:
    'This result has more than 300 points. Ask for a summary or a smaller date range.',
  chartNeedsNumbers:
    'A chart needs numeric values. View the table or ask for a numeric summary.',
  chartNoNumbers: 'There are no numeric values to chart.',
  pieNeedsOneSeries:
    'A pie chart needs one series of nonnegative values. Choose Bar to compare these values.',
  pieNeedsPositive: 'A pie chart needs at least one value greater than zero.',
  chartFailed: 'The chart could not load. View the data below.',
  chartTooManyGroups:
    'This chart splits into more than {{max}} groups. Ask for fewer groups or view the table.',

  // The card's Details popover for readers.
  databaseQuestion: 'Database question',
  findingAnswer: 'Finding your answer…',
  viewSql: 'View SQL',
  refresh: 'Refresh',

  // The question editor.
  askLabel: 'What would you like to know?',
  askYourDatabase: 'Ask your database',
  askPlaceholder: 'Ask anything about your data…',
  ask: 'Ask',
  updateAnswer: 'Update answer',
  regenerate: 'Regenerate',
  saving: 'Saving…',
  thinking: 'Thinking…',
  findingAnswerShort: 'Finding answer…',
  sql: 'SQL',
  hideSql: 'Hide SQL',
  querySql: 'Query SQL',
  sqlHint: 'Read-only SQL · ⌘ / Ctrl + Enter to run',
  runSql: 'Run SQL',
  chooseAvailableDatabase:
    'Choose an available database to update this answer.',
  undo: 'Undo',
  technicalDetails: 'Technical details',
  answer: 'Answer',
  displayAnswerAs: 'Display answer as',
  inlineAnswer: 'Inline answer',
  resultTable: 'Result table',
  updating: 'Updating…',
  sourceChanged: 'Source changed · update answer',
  questionChanged: 'Question changed · update answer',
  sqlChanged: 'SQL changed · run SQL',
  previousAnswer: 'Previous answer',
  refreshAnswer: 'Refresh answer',
  edit: 'Edit',
  insert: 'Insert',
  saveChanges: 'Save changes',
  savingQuestion: 'Saving question…',
  loadingQuestion: 'Loading question',
  questionLoadFailed: 'This question could not be loaded.',
  retry: 'Retry',
  loadingSql: 'Loading SQL',
  sqlUnavailable: 'SQL unavailable',
  databaseOpenFailed:
    'This database could not be opened. Choose Automatic or another source.',

  // Example questions the empty editor rotates through.
  exampleCustomers:
    'In the customers database, list customers by how long they’ve been around',
  exampleTickets: 'Show open tickets grouped by priority',
  exampleRevenue: 'Chart revenue by month',
  exampleCount: 'How many records are in {{table}}?',
  exampleShow: 'Show me {{table}}',
  exampleChart: 'Chart {{table}} by {{column}}',
  exampleOrdered: 'List {{table}} ordered by {{column}}',

  // The database picker.
  automatic: 'Automatic',
  aiChooses: 'AI chooses',
  letAiChoose: 'Let AI choose a database',
  databaseUnavailable: 'Database unavailable',
  allTables: '{{name}} · All tables',
  chosenAutomatically: '{{name}} · Chosen automatically',

  // The picker button's accessible names.
  databaseNamed: 'Database: {{name}}',
  databaseNamedAutomatic: 'Database: {{name}} (automatic)',
  chooseDatabase: 'Choose database',
  searchDatabases: 'Search databases',
  findDatabase: 'Find a database…',
  databases: 'Databases',
  loadingDatabases: 'Loading databases',
  noDatabasesFound: 'No databases found',

  // How an answer in the chat is shown.
  displayResults: 'Display database results',
  rowCount: { one: '{{count}} row', other: '{{count}} rows' },
  table: 'Table',
  barChart: 'Bar chart',
  lineChart: 'Line chart',
  pieChart: 'Pie chart',
  areaChart: 'Area chart',
  scatterChart: 'Scatter chart',

  // A chart's accessible name: its title, then its kind.
  chartLabel: '{{title}}. {{kind}}.',

  // Why a question has no answer.
  uncomputed: "This answer couldn't be computed. Try asking again.",
  uncomputedNarrower:
    "This answer couldn't be computed. Try a narrower question or refresh.",
  unknownColumn:
    "This answer couldn't be computed: the column {{name}} no longer exists.",
  unknownTable:
    "This answer couldn't be computed: the table {{name}} no longer exists.",
  ambiguousTable:
    "This answer couldn't be computed: more than one database has a table named {{name}}.",
  notAnOption:
    "This answer couldn't be computed: {{label}} is not an option of {{column}}.",
  typeMismatch:
    "This answer couldn't be computed: {{column}} holds {{kind}} values, which don't fit this question.",
  unsupportedUse:
    "This answer couldn't be computed: {{column}} can't be used that way.",

  // The {{kind}} in typeMismatch.
  kindText: 'text',
  kindLink: 'link',
  kindNumber: 'number',
  kindCheckbox: 'checkbox',
  kindDate: 'date',
  kindDateRange: 'date range',
  kindSelect: 'select',
  kindEntity: 'entity',
  readOnlyTable:
    'Questions can only read data you have access to. Edit records in the table or board.',
  tooManyRecords:
    'This request matches too many records. Try a narrower request.',
  cancelled: 'This request was cancelled. Try asking again.',
  offline: 'Your data could not be reached. Check your connection.',
  tryAgain: 'Something went wrong reaching your data. Try again.',
  accessChanged:
    'The account or access changed. Reopen this answer to continue.',
  readOnlySql:
    'Questions only read your data. Start with SELECT, or ask a question above.',
  readOnly: 'Questions only read your data. Ask a question about it above.',
  questionGone: 'This saved question no longer exists.',
  sqlTooLong:
    'This question’s SQL is too long to save. Shorten it and try again.',
  questionTooLong: 'This question is too long to save. Try a shorter question.',
  tableGone:
    'This table is no longer available. Choose a database and update the question.',
  chooseTable: 'Choose an available table before asking this question.',
  otherDatabase:
    'This answer reads another database. Choose Automatic or change the source, then ask again.',
  unverifiedSource: 'The answer’s source could not be verified. Try again.',
  ambiguousSource:
    'This answer reads more than one database. Choose the database it belongs to, then ask again.',
  assistantFailed: 'AI could not answer this question. Try again.',
  recordOpenFailed: 'This record could not be opened.',
  incompleteQuestion: 'AI returned an incomplete question. Try again.',
  unanswerable: 'Try a question about the properties in this database.',
  askAboutData:
    'Ask a question about your data. To make changes, use the table or board.',
  unsupportedDisplay: 'AI returned an unsupported answer display. Try again.',
  incompleteChart: 'AI returned incomplete chart settings. Try again.',
};

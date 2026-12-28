export default {
  // Shown in place of a package surface (pane, side panel section, settings
  // page) whose package is off in the current profile.
  off: 'This extension is off',
  // Shown in place of one package surface that failed to render.
  failed: 'Extension failed',
  // Toggle for the plain-text Markdown fallback of a `render: view` chat card.
  textVersionShow: 'Show text version',
  textVersionHide: 'Hide text version',
  // Under a chat card while the long operation it started runs in the
  // background; the chat may be closed meanwhile. Cancel stops it.
  taskRunning: 'Working…',
  taskCancel: 'Cancel',
  taskFailed: 'The operation failed',
  taskCancelled: 'The operation was cancelled',
  // A list an extension shortened with its contentTransform: how many items
  // it hid and which package.
  transformHidden: 'Hidden {{count}}, {{name}}',
  // Shows the hidden items again until the tab closes; the extension stays on.
  transformShow: 'Show',
  settingsAdminOnly:
    "Only a team admin can change this extension's settings for the team.",
  // Side panel section that holds the inspector sections of extensions.
  inspectorSection: 'Extensions',
  // A package's group in a composer menu did not answer in time or failed;
  // the other groups stay. Followed by a Retry button.
  composerSourceFailed: '{{name}} did not answer',
  // Banner while safe mode is on: no extension runs for the user. One line
  // per reason; `safeModeSuspect` follows when packages were cut while loading.
  safeModeManual: 'Safe mode: extensions are off',
  safeModeLaunch: 'Safe mode: the app started with extensions off',
  safeModeCrashLoop:
    'Safe mode: the app failed to load 3 times while an extension loaded',
  safeModeAgent: 'Safe mode: an agent turned extensions off',
  // Safe mode in this tab only (`?safe=1`); other tabs and devices still run extensions.
  safeModeTab: 'Safe mode in this tab: extensions are off',
  safeModeSuspect: 'Suspected: {{names}}',
  // Opens the confirmation; extensions come back as they were.
  safeModeExit: 'Exit safe mode',
  safeModeExitTitle: 'Turn extensions back on?',
  safeModeExitBody:
    'Every extension that was on before safe mode starts again, with the same permissions.',
  safeModeExitConfirm: 'Turn on',
  safeModeExitFailed: 'Could not exit safe mode',
};

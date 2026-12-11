import accountManager from './en/account-manager';
import agentAutoArchive from './en/agent-auto-archive';
import agentControls from './en/agent-controls';
import agentNavigation from './en/agent-navigation';
import agentSetup from './en/agent-setup';
import agentWork from './en/agent-work';
import appearance from './en/appearance';
import calls from './en/calls';
import channelComposer from './en/channel-composer';
import channelLabels from './en/channel-labels';
import channelSections from './en/channel-sections';
import commandMenu from './en/command-menu';
import commands from './en/commands';
import common from './en/common';
import computers from './en/computers';
import create from './en/create';
import crm from './en/crm';
import databaseAnswers from './en/database-answers';
import dynamicUiWidgets from './en/dynamic-ui-widgets';
import emailThread from './en/email-thread';
import emailViews from './en/email-views';
import entityActions from './en/entity-actions';
import entityIcons from './en/entity-icons';
import extControlPackage from './en/ext-control-package';
import extInteractiveAnswers from './en/ext-interactive-answers';
import extTeamTasks from './en/ext-team-tasks';
import extActionReview from './en/extActionReview';
import extActivityBoard from './en/extActivityBoard';
import extAgentBrowser from './en/extAgentBrowser';
import extAgentGraph from './en/extAgentGraph';
import extAgentSessionInspector from './en/extAgentSessionInspector';
import extAgentTerminals from './en/extAgentTerminals';
import extAgentTraces from './en/extAgentTraces';
import extCatalogSources from './en/extCatalogSources';
import extChatStyling from './en/extChatStyling';
import extComputerControl from './en/extComputerControl';
import extConnectionsManager from './en/extConnectionsManager';
import extConnectorDingtalk from './en/extConnectorDingtalk';
import extConnectorFeishu from './en/extConnectorFeishu';
import extConnectorTencentMeeting from './en/extConnectorTencentMeeting';
import extConnectorWecom from './en/extConnectorWecom';
import extConversationGroups from './en/extConversationGroups';
import extConversationTitles from './en/extConversationTitles';
import extDeepseekChatImport from './en/extDeepseekChatImport';
import extExternalTaskboard from './en/extExternalTaskboard';
import extensionHost from './en/extension-host';
import extensions from './en/extensions';
import extGithubAgent from './en/extGithubAgent';
import extGitlabMergeRequests from './en/extGitlabMergeRequests';
import extGitWorktrees from './en/extGitWorktrees';
import extImBots from './en/extImBots';
import extLinear from './en/extLinear';
import extMachineFiles from './en/extMachineFiles';
import extNotion from './en/extNotion';
import extOfficeReadonly from './en/extOfficeReadonly';
import extProjectMemory from './en/extProjectMemory';
import extProviderLimits from './en/extProviderLimits';
import extRalphLoops from './en/extRalphLoops';
import extReadAloud from './en/extReadAloud';
import extRussianGlossary from './en/extRussianGlossary';
import extSessionCollab from './en/extSessionCollab';
import extSessionEnvironment from './en/extSessionEnvironment';
import extSessionHandoff from './en/extSessionHandoff';
import extSessionResume from './en/extSessionResume';
import extSessionSearch from './en/extSessionSearch';
import extSharedNotes from './en/extSharedNotes';
import extSideChat from './en/extSideChat';
import extSpecialists from './en/extSpecialists';
import extSubagentClaudeCode from './en/extSubagentClaudeCode';
import extSubagentCodex from './en/extSubagentCodex';
import extTencentDocs from './en/extTencentDocs';
import extThemeCheck from './en/extThemeCheck';
import extVoiceInput from './en/extVoiceInput';
import extWorkCost from './en/extWorkCost';
import extWorkProgress from './en/extWorkProgress';
import extWorkspaceEditor from './en/extWorkspaceEditor';
import importJobs from './en/import-jobs';
import localRuntime from './en/local-runtime';
import markdownEditor from './en/markdown-editor';
import mobile from './en/mobile';
import nav from './en/nav';
import notificationsInbox from './en/notifications-inbox';
import passwords from './en/passwords';
import routineDrafts from './en/routine-drafts';
import routineMenu from './en/routine-menu';
import routineSuggestions from './en/routine-suggestions';
import roxAccount from './en/rox-account';
import runtimeSharing from './en/runtime-sharing';
import settingsBilling from './en/settings-billing';
import settingsEmail from './en/settings-email';
import settingsLanguage from './en/settings-language';
import settingsMobileApp from './en/settings-mobile-app';
import settingsNav from './en/settings-nav';
import splitMenu from './en/split-menu';
import subRoutines from './en/sub-routines';
import suggestions from './en/suggestions';
import tabs from './en/tabs';
import teamAgents from './en/team-agents';
import tutorials from './en/tutorials';
import viewMenus from './en/view-menus';

/**
 * English, the source catalog. Each namespace lives in its own file under
 * `./en`; translations in `./<language>.ts` mirror these keys.
 */
export default {
  accountManager,
  agentAutoArchive,
  agentControls,
  agentNavigation,
  agentSetup,
  agentWork,
  appearance,
  calls,
  channelComposer,
  channelLabels,
  channelSections,
  commandMenu,
  commands,
  common,
  computers,
  create,
  crm,
  databaseAnswers,
  dynamicUiWidgets,
  emailThread,
  emailViews,
  entityActions,
  entityIcons,
  extActionReview,
  extActivityBoard,
  extAgentBrowser,
  extAgentGraph,
  extAgentSessionInspector,
  extAgentTerminals,
  extAgentTraces,
  extCatalogSources,
  extChatStyling,
  extComputerControl,
  extConnectionsManager,
  extConnectorDingtalk,
  extConnectorFeishu,
  extConnectorTencentMeeting,
  extConnectorWecom,
  extControlPackage,
  extConversationGroups,
  extConversationTitles,
  extDeepseekChatImport,
  extensionHost,
  extensions,
  extExternalTaskboard,
  extGithubAgent,
  extGitlabMergeRequests,
  extGitWorktrees,
  extImBots,
  extInteractiveAnswers,
  extLinear,
  extMachineFiles,
  extNotion,
  extOfficeReadonly,
  extProjectMemory,
  extProviderLimits,
  extRalphLoops,
  extReadAloud,
  extRussianGlossary,
  extSessionCollab,
  extSessionEnvironment,
  extSessionHandoff,
  extSessionResume,
  extSessionSearch,
  extSharedNotes,
  extSideChat,
  extSpecialists,
  extSubagentClaudeCode,
  extSubagentCodex,
  extTeamTasks,
  extTencentDocs,
  extThemeCheck,
  extVoiceInput,
  extWorkCost,
  extWorkProgress,
  extWorkspaceEditor,
  importJobs,
  localRuntime,
  markdownEditor,
  mobile,
  nav,
  notificationsInbox,
  passwords,
  routineDrafts,
  routineMenu,
  routineSuggestions,
  roxAccount,
  runtimeSharing,
  settingsBilling,
  settingsEmail,
  settingsLanguage,
  settingsMobileApp,
  settingsNav,
  splitMenu,
  subRoutines,
  suggestions,
  tabs,
  teamAgents,
  tutorials,
  viewMenus,
};

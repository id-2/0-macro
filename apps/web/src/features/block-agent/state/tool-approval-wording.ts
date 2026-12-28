/**
 * What a held tool call wants to do, in words a person reads at a glance:
 * "read your email", not `ListInboxes {"limit": 5}`. `whose` is the
 * possessive of the owner whose access the call spends ("your", "Alice's"),
 * or "on behalf of" them in a language without one.
 */

import { type TranslationKey, t } from '@app/lib/i18n';
import type { ToolName as RoxToolName } from '@service-cognition/generated/tools/tool';

type Wording = Extract<TranslationKey, `agentToolWording.${string}`>;

/**
 * Every Macro tool, so a new one does not type-check until it is worded.
 * `null` for the tools that use nobody's access and so are never held.
 */
const ROX_TOOLS: Record<RoxToolName, Wording | null> = {
  SetCompanyLogo: 'agentToolWording.SetCompanyLogo',
  AddCompanyDomain: 'agentToolWording.AddCompanyDomain',
  AddSharedCalendarEvent: 'agentToolWording.AddSharedCalendarEvent',
  AddToPipeline: 'agentToolWording.AddToPipeline',
  BashCodeExecution: 'agentToolWording.BashCodeExecution',
  BulkSetEntityPropertyOptions: 'agentToolWording.BulkSetEntityPropertyOptions',
  CalculateSpreadsheet: 'agentToolWording.CalculateSpreadsheet',
  // The agent's own permissions: no one's data, never held.
  ChangePermissions: null,
  ChangeBooking: 'agentToolWording.ChangeBooking',
  Comment: 'agentToolWording.Comment',
  CommentOnText: 'agentToolWording.CommentOnText',
  ConfigureAgent: 'agentToolWording.ConfigureAgent',
  ConfigureBot: 'agentToolWording.ConfigureBot',
  ConfigureHomeWidgets: 'agentToolWording.ConfigureHomeWidgets',
  ConnectMcpServer: 'agentToolWording.ConnectMcpServer',
  ContentSearch: 'agentToolWording.ContentSearch',
  CreateBookingLink: 'agentToolWording.CreateBookingLink',
  CreateBot: 'agentToolWording.CreateBot',
  CreateCalendarEvent: 'agentToolWording.CreateCalendarEvent',
  CreateChannel: 'agentToolWording.CreateChannel',
  CreateCompany: 'agentToolWording.CreateCompany',
  CreateConfirmedCalendarEvent: 'agentToolWording.CreateConfirmedCalendarEvent',
  CreateContact: 'agentToolWording.CreateContact',
  CreateDocument: 'agentToolWording.CreateDocument',
  CreateForm: 'agentToolWording.CreateForm',
  CreateImportEntity: 'agentToolWording.CreateImportEntity',
  CreateInitiative: 'agentToolWording.CreateInitiative',
  CreatePipeline: 'agentToolWording.CreatePipeline',
  CreateProject: 'agentToolWording.CreateProject',
  CreateRoutine: 'agentToolWording.CreateRoutine',
  CreateSkill: 'agentToolWording.CreateSkill',
  CreateTag: 'agentToolWording.CreateTag',
  DeleteBot: 'agentToolWording.DeleteBot',
  DeleteCalendarEvent: 'agentToolWording.DeleteCalendarEvent',
  DeleteCallRecord: 'agentToolWording.DeleteCallRecord',
  DeleteChannelMessage: 'agentToolWording.DeleteChannelMessage',
  DeleteDatabaseView: 'agentToolWording.DeleteDatabaseView',
  DeleteComment: 'agentToolWording.DeleteComment',
  DeleteImportEntity: 'agentToolWording.DeleteImportEntity',
  DeleteInitiative: 'agentToolWording.DeleteInitiative',
  DeleteRoutine: 'agentToolWording.DeleteRoutine',
  DeleteTag: 'agentToolWording.DeleteTag',
  DescribeDatabase: 'agentToolWording.DescribeDatabase',
  DiscoverConnectors: null,
  DescribeCodeTools: null,
  DispatchCodingAgent: 'agentToolWording.DispatchCodingAgent',
  DuplicateItem: 'agentToolWording.DuplicateItem',
  EditBookingLink: 'agentToolWording.EditBookingLink',
  ApplyCanvasEdits: 'agentToolWording.ApplyCanvasEdits',
  EditCanvas: 'agentToolWording.EditCanvas',
  EditChannelMessage: 'agentToolWording.EditChannelMessage',
  EditDocument: 'agentToolWording.EditDocument',
  EditComment: 'agentToolWording.EditComment',
  EditForm: 'agentToolWording.EditForm',
  EditPipeline: 'agentToolWording.EditPipeline',
  EditPresentation: 'agentToolWording.EditPresentation',
  EditSpreadsheet: 'agentToolWording.EditSpreadsheet',
  EditTag: 'agentToolWording.EditTag',
  EditWordDocument: 'agentToolWording.EditWordDocument',
  ExportPipelineCsv: 'agentToolWording.ExportPipelineCsv',
  FindPipelineEntries: 'agentToolWording.FindPipelineEntries',
  ExecuteCode: 'agentToolWording.ExecuteCode',
  GenerateObject: 'agentToolWording.GenerateObject',
  Decide: 'agentToolWording.Decide',
  GenerateImage: 'agentToolWording.GenerateImage',
  GetBookingInsights: 'agentToolWording.GetBookingInsights',
  GetBookingRescheduleSlots: 'agentToolWording.GetBookingRescheduleSlots',
  GetBotWebhooks: 'agentToolWording.GetBotWebhooks',
  GetCompany: 'agentToolWording.GetCompany',
  GetEntityProperties: 'agentToolWording.GetEntityProperties',
  GetTeamAvailability: 'agentToolWording.GetTeamAvailability',
  GetUserActivity: 'agentToolWording.GetUserActivity',
  GetThread: 'agentToolWording.GetThread',
  ImportCompaniesCsv: 'agentToolWording.ImportCompaniesCsv',
  ImportFromLinear: 'agentToolWording.ImportFromLinear',
  ImportFromJira: 'agentToolWording.ImportFromJira',
  ImportFromAsana: 'agentToolWording.ImportFromAsana',
  ImportFromClickup: 'agentToolWording.ImportFromClickup',
  ImportFromHubspot: 'agentToolWording.ImportFromHubspot',
  ImportFromGoogleDrive: 'agentToolWording.ImportFromGoogleDrive',
  ImportFromAttio: 'agentToolWording.ImportFromAttio',
  ImportFromNotion: 'agentToolWording.ImportFromNotion',
  ImportNotionPage: 'agentToolWording.ImportNotionPage',
  ImportPipelineCsv: 'agentToolWording.ImportPipelineCsv',
  IssueBotCredential: 'agentToolWording.IssueBotCredential',
  ListAgents: 'agentToolWording.ListAgents',
  ListBookings: 'agentToolWording.ListBookings',
  ListBookingLinks: 'agentToolWording.ListBookingLinks',
  ListBots: 'agentToolWording.ListBots',
  ListCalendarEvents: 'agentToolWording.ListCalendarEvents',
  ListCalendars: 'agentToolWording.ListCalendars',
  ListCodingAgents: 'agentToolWording.ListCodingAgents',
  ListAgentUpdates: 'agentToolWording.ListAgentUpdates',
  ListCompanies: 'agentToolWording.ListCompanies',
  ListDatabases: 'agentToolWording.ListDatabases',
  ListEntities: 'agentToolWording.ListEntities',
  ListForms: 'agentToolWording.ListForms',
  ListImportEntities: 'agentToolWording.ListImportEntities',
  ListInboxes: 'agentToolWording.ListInboxes',
  ListInitiatives: 'agentToolWording.ListInitiatives',
  ListLabels: 'agentToolWording.ListLabels',
  ListNotifications: 'agentToolWording.ListNotifications',
  ListPipelines: 'agentToolWording.ListPipelines',
  ListRoutines: 'agentToolWording.ListRoutines',
  ListSkills: 'agentToolWording.ListSkills',
  ListTags: 'agentToolWording.ListTags',
  ListTeamMembers: 'agentToolWording.ListTeamMembers',
  LoadTools: null,
  LogTime: 'agentToolWording.LogTime',
  ManageBotChannelAccess: 'agentToolWording.ManageBotChannelAccess',
  ManageChannelParticipants: 'agentToolWording.ManageChannelParticipants',
  MarkNotificationsDone: 'agentToolWording.MarkNotificationsDone',
  MarkNotificationsSeen: 'agentToolWording.MarkNotificationsSeen',
  MergeRecords: 'agentToolWording.MergeRecords',
  MoveToProject: 'agentToolWording.MoveToProject',
  MoveToTrash: 'agentToolWording.MoveToTrash',
  MuteNotifications: 'agentToolWording.MuteNotifications',
  NameSearch: 'agentToolWording.NameSearch',
  OpenDirectMessage: 'agentToolWording.OpenDirectMessage',
  PreviewMerge: 'agentToolWording.PreviewMerge',
  QueryDatabase: 'agentToolWording.QueryDatabase',
  ReactToChannelMessage: 'agentToolWording.ReactToChannelMessage',
  ReadActivity: 'agentToolWording.ReadActivity',
  ReadBookingSettings: 'agentToolWording.ReadBookingSettings',
  ReadCalendarEvent: 'agentToolWording.ReadCalendarEvent',
  ReadCallRecord: 'agentToolWording.ReadCallRecord',
  ReadChannelMessageContext: 'agentToolWording.ReadChannelMessageContext',
  ReadChannelMessages: 'agentToolWording.ReadChannelMessages',
  ReadChannelThread: 'agentToolWording.ReadChannelThread',
  CreateAgentSession: 'agentToolWording.CreateAgentSession',
  ManageAgentSession: 'agentToolWording.ManageAgentSession',
  ReadAgentSessionSharing: 'agentToolWording.ReadAgentSessionSharing',
  ReadTimeEntries: 'agentToolWording.ReadTimeEntries',
  UpdateAgentSessionSharing: 'agentToolWording.UpdateAgentSessionSharing',
  ReadAgentSession: 'agentToolWording.ReadAgentSession',
  ReadChat: 'agentToolWording.ReadChat',
  ReadCodeDocs: null,
  ReadCanvas: 'agentToolWording.ReadCanvas',
  RenderCanvas: 'agentToolWording.RenderCanvas',
  ReadContent: 'agentToolWording.ReadContent',
  ReadDiscussion: 'agentToolWording.ReadDiscussion',
  ReadHomeWidgets: 'agentToolWording.ReadHomeWidgets',
  ReadDesign: 'agentToolWording.ReadDesign',
  ReadForm: 'agentToolWording.ReadForm',
  ReadIllustratorDocument: 'agentToolWording.ReadIllustratorDocument',
  ReadInitiative: 'agentToolWording.ReadInitiative',
  ReadInitiativeActivity: 'agentToolWording.ReadInitiativeActivity',
  ReadMemory: 'agentToolWording.ReadMemory',
  ReadMetadata: 'agentToolWording.ReadMetadata',
  ReadPhotoshopDocument: 'agentToolWording.ReadPhotoshopDocument',
  ReadPresentation: 'agentToolWording.ReadPresentation',
  RenderPresentation: 'agentToolWording.RenderPresentation',
  ReadProject: 'agentToolWording.ReadProject',
  ReadRoutine: 'agentToolWording.ReadRoutine',
  ReadSkill: 'agentToolWording.ReadSkill',
  ReadSpreadsheet: 'agentToolWording.ReadSpreadsheet',
  ReadThread: 'agentToolWording.ReadThread',
  ReadWordDocument: 'agentToolWording.ReadWordDocument',
  RemoveCompanyDomain: 'agentToolWording.RemoveCompanyDomain',
  RemoveFromPipeline: 'agentToolWording.RemoveFromPipeline',
  RenameChannel: 'agentToolWording.RenameChannel',
  RenameDocument: 'agentToolWording.RenameDocument',
  RenameItem: 'agentToolWording.RenameItem',
  ResolveComment: 'agentToolWording.ResolveComment',
  RunRoutine: 'agentToolWording.RunRoutine',
  SaveDatabaseQuery: 'agentToolWording.SaveDatabaseQuery',
  SaveDatabaseView: 'agentToolWording.SaveDatabaseView',
  SearchSkills: 'agentToolWording.SearchSkills',
  SearchTools: null,
  ShowPermissions: null,
  SelfKnowledge: null,
  SendChannelMessage: 'agentToolWording.SendChannelMessage',
  SendConfirmedEmail: 'agentToolWording.SendConfirmedEmail',
  SendEmail: 'agentToolWording.SendEmail',
  SetEntityProperty: 'agentToolWording.SetEntityProperty',
  SetFavorite: 'agentToolWording.SetFavorite',
  SetFormAccess: 'agentToolWording.SetFormAccess',
  SetSenderPolicy: 'agentToolWording.SetSenderPolicy',
  ShareWithChannel: 'agentToolWording.ShareWithChannel',
  Subagent: 'agentToolWording.Subagent',
  SuggestEdit: 'agentToolWording.SuggestEdit',
  Delegate: 'agentToolWording.Delegate',
  StopRun: 'agentToolWording.StopRun',
  MessageRun: 'agentToolWording.MessageRun',
  SearchRuns: 'agentToolWording.SearchRuns',
  ReadRun: 'agentToolWording.ReadRun',
  TextEditorCodeExecution: 'agentToolWording.TextEditorCodeExecution',
  UpdateBookingSettings: 'agentToolWording.UpdateBookingSettings',
  UpdateCalendarEvent: 'agentToolWording.UpdateCalendarEvent',
  UpdateCallRecord: 'agentToolWording.UpdateCallRecord',
  UpdateInitiative: 'agentToolWording.UpdateInitiative',
  UpdateInitiativeSharing: 'agentToolWording.UpdateInitiativeSharing',
  UpdatePipelineEntries: 'agentToolWording.UpdatePipelineEntries',
  UpdateMemory: 'agentToolWording.UpdateMemory',
  UpdateRoutine: 'agentToolWording.UpdateRoutine',
  UpdateSharing: 'agentToolWording.UpdateSharing',
  UpdateThreadLabels: 'agentToolWording.UpdateThreadLabels',
  UploadFile: 'agentToolWording.UploadFile',
  WebFetch: null,
  WebSearch: null,
  SearchExtensions: null,
  ReadExtension: 'agentToolWording.ReadExtension',
  ReadExtensionHealth: 'agentToolWording.ReadExtensionHealth',
  ReadExtensionSurfaces: 'agentToolWording.ReadExtensionSurfaces',
  ListProfileExtensions: 'agentToolWording.ListProfileExtensions',
  PlanExtensionChange: 'agentToolWording.PlanExtensionChange',
  ApplyExtensionChange: 'agentToolWording.ApplyExtensionChange',
  DraftExtension: 'agentToolWording.DraftExtension',
  RevokeExtensionPermissions: 'agentToolWording.RevokeExtensionPermissions',
  DeleteExtensionData: 'agentToolWording.DeleteExtensionData',
  SetExtensionSafeMode: 'agentToolWording.SetExtensionSafeMode',
  kb_create: 'agentToolWording.kb_create',
  kb_get: 'agentToolWording.kb_get',
  kb_search: 'agentToolWording.kb_search',
  kb_smartgroup_run: 'agentToolWording.kb_smartgroup_run',
  kb_tag: 'agentToolWording.kb_tag',
  skills_list: 'agentToolWording.skills_list',
  skills_load: 'agentToolWording.skills_load',
  skills_read: 'agentToolWording.skills_read',
  skills_unload: 'agentToolWording.skills_unload',
};

function isMacroTool(tool: string): tool is RoxToolName {
  return Object.hasOwn(ROX_TOOLS, tool);
}

/** `ListEntities` → `list entities`, `linear-create-issue` → `linear create issue`. */
function toolWords(tool: string): string {
  return tool
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[-_]+/g, ' ')
    .trim()
    .toLowerCase();
}

/** The verb phrase for a held call, e.g. `read your email`. */
export function describeToolCall(
  server: { slug: string; name: string },
  tool: string,
  whose: string
): string {
  if (server.slug !== 'macro') {
    return t('agentToolWording.appTool', {
      whose,
      app: server.name,
      tool: toolWords(tool),
    });
  }
  // A tool newer than this build, or one never held, reads by its name.
  const wording = isMacroTool(tool) ? ROX_TOOLS[tool] : null;
  return wording
    ? t(wording, { whose })
    : t('agentToolWording.roxTool', { whose, tool: toolWords(tool) });
}

/**
 * What approving a call for good covers, as a verb phrase: the same tool on
 * Macro, whose one server reaches all of the owner's data, or the whole
 * connected app.
 */
export function describeStandingApproval(
  server: { slug: string; name: string },
  tool: string,
  whose: string
): string {
  return server.slug === 'macro'
    ? describeToolCall(server, tool, whose)
    : t('agentToolWording.app', { whose, app: server.name });
}

/** Whose access a call spends, when it is the reader's. */
export const yours = () => t('agentToolWording.yours');

/** Whose access a call spends, when the owner's name is not known. */
export const owners = () => t('agentToolWording.owners');

/**
 * Whose access a call spends, by the owner's name: in English `Alice Seed` →
 * `Alice Seed's`, and a name ending in s takes a bare apostrophe.
 */
export function possessive(name: string): string {
  return name.endsWith('s')
    ? t('agentToolWording.ownedByS', { name })
    : t('agentToolWording.ownedBy', { name });
}

//! Rox's own tools, by the type of action each one is.

use super::{
    ActionClass, ActionType, HardAction, Recipients, email_recipients, emails, normalize_recipient,
};
use serde_json::Value;

/// What the tool `name` does; asked about when it has no entry.
pub(super) fn class_of(name: &str) -> ActionClass {
    TOOLS
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map_or(ActionClass::AlwaysAsk, |(class, _)| *class)
}

/// Whether the tables name the tool, so a new one is not forgotten.
#[must_use]
pub fn is_listed(name: &str) -> bool {
    TOOLS.iter().any(|(_, names)| names.contains(&name))
}

/// Words in a connected tool's name that say it reaches people or deletes.
/// Nothing else is known about such a tool, so it is asked about whatever the
/// owner's mode for connected apps.
const REACHING_WORDS: [&str; 18] = [
    "send", "reply", "forward", "post", "publish", "message", "mail", "email", "invite", "share",
    "comment", "event", "delete", "remove", "purge", "destroy", "erase", "revoke",
];

/// Words that put it on the list always left to the owner.
const PAYMENT_WORDS: [&str; 8] = [
    "pay", "payment", "payments", "charge", "checkout", "purchase", "refund", "transfer",
];
const PASSWORD_WORDS: [&str; 2] = ["password", "passwords"];

/// What a connected app's tool does, as far as its name tells.
pub(super) fn connected_class(tool: &str) -> ActionClass {
    let words = words(tool);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&PAYMENT_WORDS) {
        ActionClass::Hard(HardAction::Payment)
    } else if has(&PASSWORD_WORDS) {
        ActionClass::Hard(HardAction::PasswordChange)
    } else if has(&REACHING_WORDS) {
        ActionClass::AlwaysAsk
    } else {
        ActionClass::Typed(ActionType::UseConnectedApp)
    }
}

/// The lowercase words of a tool name in any case style.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut after_lowercase = false;
    for character in name.chars() {
        let starts_word = character.is_uppercase() && after_lowercase;
        if !character.is_alphanumeric() || starts_word {
            words.push(String::new());
        }
        if character.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(character.to_lowercase());
        }
        after_lowercase = character.is_lowercase();
    }
    words
}

/// Whom a call to the tool `name` reaches, for the tools that say so.
pub(super) fn recipients(name: &str, arguments: &Value) -> Recipients {
    match name {
        "SendEmail" | "SendConfirmedEmail" => email_recipients(arguments),
        "CreateCalendarEvent" | "CreateConfirmedCalendarEvent" => emails(arguments, &["attendees"]),
        // The one spelling the tool itself reads. A second one could name
        // another channel than the message goes to.
        "SendChannelMessage" => arguments
            .get("channel_id")
            .and_then(Value::as_str)
            .map_or(Recipients::Unknown, |channel| {
                Recipients::Known(vec![normalize_recipient(&format!("channel:{channel}"))])
            }),
        _ => Recipients::Unknown,
    }
}

/// The web address a call to the tool `name` has Rox open, for the tools that
/// take one. Rox looks a company up on the site of a domain it is given.
pub(super) fn opened_address<'a>(name: &str, arguments: &'a Value) -> Option<&'a Value> {
    match name {
        "WebFetch" => Some(&arguments["url"]),
        "SetCompanyLogo" => arguments["logo"].get("url"),
        "AddCompanyDomain" => Some(&arguments["domain"]),
        "CreateCompany" => arguments.get("domain").filter(|domain| !domain.is_null()),
        _ => None,
    }
}

const TOOLS: &[(ActionClass, &[&str])] = &[
    (ActionClass::Typed(ActionType::Read), READ),
    (ActionClass::Session, SESSION),
    (ActionClass::Memory, &["UpdateMemory"]),
    (
        ActionClass::BotSettings,
        &["ConfigureAgent", "ConfigureBot"],
    ),
    (
        ActionClass::Typed(ActionType::EditWorkspace),
        EDIT_WORKSPACE,
    ),
    (
        ActionClass::Typed(ActionType::SendEmail),
        &["SendEmail", "SendConfirmedEmail"],
    ),
    (
        ActionClass::Typed(ActionType::SendMessage),
        &[
            "Comment",
            "CommentOnText",
            "EditChannelMessage",
            "EditComment",
            "OpenDirectMessage",
            "ReactToChannelMessage",
            "ResolveComment",
            "SendChannelMessage",
        ],
    ),
    (
        ActionClass::Typed(ActionType::ChangeCalendar),
        &[
            "AddSharedCalendarEvent",
            "ChangeBooking",
            "CreateBookingLink",
            "CreateCalendarEvent",
            "CreateConfirmedCalendarEvent",
            "DeleteCalendarEvent",
            "EditBookingLink",
            "UpdateBookingSettings",
            "UpdateCalendarEvent",
        ],
    ),
    (
        ActionClass::Typed(ActionType::ShareAccess),
        &[
            "SetFormAccess",
            "ShareWithChannel",
            "UpdateAgentSessionSharing",
            "UpdateInitiativeSharing",
            "UpdateSharing",
        ],
    ),
    (
        ActionClass::Typed(ActionType::ManagePeople),
        &[
            "CreateChannel",
            "ManageBotChannelAccess",
            "ManageChannelParticipants",
            "RenameChannel",
        ],
    ),
    (
        ActionClass::Typed(ActionType::StartWork),
        &[
            "CreateBot",
            "CreateRoutine",
            "ImportFromAsana",
            "ImportFromAttio",
            "ImportFromClickup",
            "ImportFromGoogleDrive",
            "ImportFromHubspot",
            "ImportFromJira",
            "ImportFromLinear",
            "ImportFromNotion",
            "ImportNotionPage",
            "RunRoutine",
            "UpdateRoutine",
        ],
    ),
    (
        ActionClass::Asked(ActionType::StartWork),
        &[
            "CreateAgentSession",
            "DispatchCodingAgent",
            "ManageAgentSession",
            "Subagent",
        ],
    ),
    // What a skill says, agents do, this one's other sessions included.
    (
        ActionClass::Asked(ActionType::EditWorkspace),
        &["CreateSkill"],
    ),
    (
        ActionClass::Typed(ActionType::ActOnWebsite),
        &["ext__rox_agent_browser__browser_run"],
    ),
    (
        ActionClass::Typed(ActionType::ChangeSettings),
        &[
            "ConnectMcpServer",
            "RevokeExtensionPermissions",
            "SetExtensionSafeMode",
        ],
    ),
    // An extension can bring tools and permissions of its own, and a skill
    // can be loaded into another session, which then follows it.
    (
        ActionClass::AlwaysAsk,
        &[
            "ApplyExtensionChange",
            "MergeRecords",
            "skills_load",
            "skills_unload",
        ],
    ),
    (
        ActionClass::Hard(HardAction::IrreversibleDeletion),
        &[
            "DeleteBot",
            "DeleteCallRecord",
            "DeleteChannelMessage",
            "DeleteComment",
            "DeleteExtensionData",
            "DeleteInitiative",
            "DeleteRoutine",
            "DeleteTag",
        ],
    ),
    (
        ActionClass::Hard(HardAction::OwnerDecision),
        &["DecideReview", "IssueBotCredential"],
    ),
];

/// Work the session does for itself: running code, whose requests are checked
/// one by one, finding tools, showing or asking the owner something, and
/// handing them its browser or closing it.
const SESSION: &[&str] = &[
    "AskUser",
    "DescribeCodeTools",
    "DisplayResults",
    "ExecuteCode",
    "GetReview",
    "LoadTools",
    "PresentReview",
    "ReadCodeDocs",
    "ReadToolResult",
    "SearchTools",
    "ext__rox_agent_browser__browser_close",
    "ext__rox_agent_browser__browser_request_takeover",
];

const READ: &[&str] = &[
    "CalculateSpreadsheet",
    "ContentSearch",
    "Decide",
    "DescribeDatabase",
    "DiscoverConnectors",
    "ExportPipelineCsv",
    "FindPipelineEntries",
    "GenerateObject",
    "GetBookingInsights",
    "GetBookingRescheduleSlots",
    "GetBotWebhooks",
    "GetCompany",
    "GetEntityProperties",
    "GetTeamAvailability",
    "GetThread",
    "GetUserActivity",
    "ListAgentUpdates",
    "ListAgents",
    "ListBookingLinks",
    "ListBookings",
    "ListBots",
    "ListCalendarEvents",
    "ListCalendars",
    "ListCodingAgents",
    "ListCompanies",
    "ListDatabases",
    "ListEntities",
    "ListForms",
    "ListImportEntities",
    "ListInboxes",
    "ListInitiatives",
    "ListLabels",
    "ListNotifications",
    "ListPipelines",
    "ListProfileExtensions",
    "ListRoutines",
    "ListSkills",
    "ListTags",
    "ListTeamMembers",
    "NameSearch",
    "PlanExtensionChange",
    "PreviewMerge",
    "ReadActivity",
    "ReadAgentSession",
    "ReadAgentSessionSharing",
    "ReadBookingSettings",
    "ReadCalendarEvent",
    "ReadCallRecord",
    "ReadCanvas",
    "ReadChannelMessageContext",
    "ReadChannelMessages",
    "ReadChannelThread",
    "ReadChat",
    "ReadContent",
    "ReadDesign",
    "ReadDiscussion",
    "ReadExtension",
    "ReadExtensionHealth",
    "ReadExtensionSurfaces",
    "ReadForm",
    "ReadIllustratorDocument",
    "ReadInitiative",
    "ReadInitiativeActivity",
    "ReadMemory",
    "ReadMetadata",
    "ReadPhotoshopDocument",
    "ReadPresentation",
    "ReadProject",
    "ReadRoutine",
    "ReadSkill",
    "ReadSpreadsheet",
    "ReadThread",
    "ReadTimeEntries",
    "ReadWordDocument",
    "RenderCanvas",
    "RenderPresentation",
    "SearchExtensions",
    "SearchSkills",
    "SelfKnowledge",
    "WebFetch",
    "WebSearch",
    "ext__rox_agent_browser__browser_open",
    "ext__rox_agent_browser__browser_preview",
    "ext__rox_agent_browser__browser_read",
    "kb_get",
    "kb_search",
    "skills_list",
    "skills_read",
    "task_pull_requests",
];

const EDIT_WORKSPACE: &[&str] = &[
    "AddCompanyDomain",
    "AddToPipeline",
    "ApplyCanvasEdits",
    "BulkSetEntityPropertyOptions",
    "CreateChannelMediaUpload",
    "CreateCompany",
    "CreateContact",
    "CreateDocument",
    "CreateForm",
    "CreateImportEntity",
    "CreateInitiative",
    "CreatePipeline",
    "CreateProject",
    "CreateTag",
    "DeleteDatabaseView",
    "DeleteImportEntity",
    "DuplicateItem",
    "EditCanvas",
    "EditDocument",
    "EditForm",
    "EditPipeline",
    "EditPresentation",
    "EditSpreadsheet",
    "EditTag",
    "EditWordDocument",
    "GenerateImage",
    "ImportCompaniesCsv",
    "ImportPipelineCsv",
    "LogTime",
    "MarkNotificationsDone",
    "MarkNotificationsSeen",
    "MoveToProject",
    "MoveToTrash",
    "MuteNotifications",
    "QueryDatabase",
    "RemoveCompanyDomain",
    "RemoveFromPipeline",
    "RenameDocument",
    "RenameItem",
    "SaveDatabaseQuery",
    "SaveDatabaseView",
    "SetCompanyLogo",
    "SetEntityProperty",
    "SetFavorite",
    "SetSenderPolicy",
    "UpdateCallRecord",
    "UpdateInitiative",
    "UpdatePipelineEntries",
    "UpdateThreadLabels",
    "UploadFile",
    "kb_create",
    "kb_smartgroup_run",
    "kb_tag",
    "link_task",
    "set_pull_request",
];

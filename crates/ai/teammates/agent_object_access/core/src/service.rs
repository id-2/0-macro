//! Every policy step around [`crate::policy::decide`]: load what the agent
//! holds, decide, log refusals; validate and answer requests.
use chrono::{DateTime, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::{
    contents::{AgentTasks, ObjectContents, Opened, digest, select},
    models::{
        AccessLevel, AccessRequest, AgentDefault, Answer, Decision, Denial, DenyReason, EmailPart,
        FragmentSelector, Grant, MAX_OBJECT_ID, MAX_REASON, Need, ObjectRef, RequestStatus,
    },
    policy::{decide, decide_approved},
    ports::{AccessError, AccessRepository, Holdings},
};

/// An unanswered request lapses this long after it is made.
pub const REQUEST_LIFETIME: TimeDelta = TimeDelta::hours(24);

/// What an agent asks a person for.
#[derive(Clone, Debug)]
pub struct NewAccessRequest {
    /// The asking agent.
    pub agent: RoxUserIdStr<'static>,
    /// The person whose object it is.
    pub owner: RoxUserIdStr<'static>,
    /// The object.
    pub object: ObjectRef,
    /// The level; never [`AccessLevel::Hidden`].
    pub level: AccessLevel,
    /// The fragment, exactly when `level` is [`AccessLevel::ReadFragment`].
    pub fragment: Option<FragmentSelector>,
    /// Whether it also asks to send what it reads to an external model.
    pub external_model: bool,
    /// The task it is for.
    pub task: Uuid,
    /// Why, in the agent's words; 1 to [`MAX_REASON`] characters.
    pub reason: String,
}

/// Graded agent access over a repository.
pub struct AgentObjectAccess<R> {
    repository: R,
}

fn invalid(text: &str) -> AccessError {
    AccessError::Invalid(text.to_owned())
}

fn check_object(object: &ObjectRef) -> Result<(), AccessError> {
    let length = object.id.chars().count();
    if length == 0 || length > MAX_OBJECT_ID || object.id.contains('\0') {
        return Err(invalid("object id must be 1 to 200 characters"));
    }
    Ok(())
}

fn future(expires_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Result<(), AccessError> {
    match expires_at {
        Some(expires_at) if expires_at <= now => Err(invalid("a grant must expire in the future")),
        _ => Ok(()),
    }
}

fn check_fragment(
    object: &ObjectRef,
    level: AccessLevel,
    fragment: Option<&FragmentSelector>,
) -> Result<(), AccessError> {
    match (level, fragment) {
        (AccessLevel::ReadFragment, Some(fragment)) => fragment
            .validate(object.kind)
            .map_err(|error| AccessError::Invalid(error.to_string())),
        (AccessLevel::ReadFragment, None) => Err(invalid("read_fragment needs a fragment")),
        (_, Some(_)) => Err(invalid("only read_fragment takes a fragment")),
        (_, None) => Ok(()),
    }
}

fn check_request(new: &NewAccessRequest) -> Result<(), AccessError> {
    check_object(&new.object)?;
    if new.level == AccessLevel::Hidden {
        return Err(invalid("hidden is not something to ask for"));
    }
    check_fragment(&new.object, new.level, new.fragment.as_ref())?;
    let reason_length = new.reason.trim().chars().count();
    if reason_length == 0 || new.reason.chars().count() > MAX_REASON || new.reason.contains('\0') {
        return Err(invalid("reason must be 1 to 500 characters"));
    }
    Ok(())
}

/// What an agent needs to be given what `request` asks for. Whatever an agent
/// reads enters its conversation, which goes to a model outside Rox: every
/// session's model is external today. So content needs the external model
/// flag as well, and is checked here, where it is read: later the
/// conversation no longer tells which object a text came from.
fn need_of(request: &AccessRequest) -> Need {
    match request.level {
        AccessLevel::Hidden | AccessLevel::Discover => Need::Discover,
        AccessLevel::ReadMetadata => Need::ReadMetadata,
        AccessLevel::ReadFragment | AccessLevel::ReadContent | AccessLevel::Modify => {
            Need::ExternalModel(request.fragment.clone())
        }
    }
}

async fn open(
    request: &AccessRequest,
    contents: &dyn ObjectContents,
) -> Result<Opened, AccessError> {
    let (owner, object) = (&request.owner, &request.object);
    let opened = match (request.level, &request.fragment) {
        (AccessLevel::Hidden | AccessLevel::Discover, _) => contents
            .metadata(owner, object)
            .await?
            .map(|_| Opened::Exists),
        (AccessLevel::ReadMetadata, _) => contents
            .metadata(owner, object)
            .await?
            .map(Opened::Metadata),
        (
            _,
            Some(FragmentSelector::Email {
                part: EmailPart::Attachment,
                attachment_id,
            }),
        ) => contents
            .attachment_text(owner, object, attachment_id.as_deref().unwrap_or_default())
            .await?
            .map(Opened::Text),
        (_, Some(FragmentSelector::Document { range })) => {
            match contents.text(owner, object).await? {
                None => None,
                Some(text) => {
                    let text = select(&text, *range);
                    if request.fragment_digest != Some(digest(text)) {
                        return Err(AccessError::Changed);
                    }
                    Some(Opened::Text(text.to_owned()))
                }
            }
        }
        (_, None | Some(FragmentSelector::Email { .. })) => {
            contents.text(owner, object).await?.map(Opened::Text)
        }
    };
    opened.ok_or(AccessError::NotFound)
}

impl<R: AccessRepository> AgentObjectAccess<R> {
    /// Over `repository`.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// May `agent`, working on `task`, do `need` with `owner`'s `object`
    /// now? `task` must be one [`AgentTasks::works_on`] confirmed. A refusal
    /// is logged without content; when it cannot be, or storage fails, the
    /// error must be treated as a refusal.
    pub async fn check(
        &self,
        agent: &RoxUserIdStr<'static>,
        owner: &RoxUserIdStr<'static>,
        object: &ObjectRef,
        task: Option<Uuid>,
        need: &Need,
    ) -> Result<Decision, AccessError> {
        check_object(object)?;
        let object = &object.clone().canonical();
        let selector = match need {
            Need::ReadFragment(fragment) | Need::ExternalModel(Some(fragment)) => Some(fragment),
            _ => None,
        };
        if let Some(fragment) = selector {
            fragment
                .validate(object.kind)
                .map_err(|error| AccessError::Invalid(error.to_string()))?;
        }
        let Holdings { default, grants } =
            self.repository.holdings(agent, owner, object, task).await?;
        // After the read, so no grant counts past its expiry.
        let now = Utc::now();
        let decision = decide(default.as_ref(), &grants, task, need, now);
        if let Decision::Deny(reason) = decision {
            self.log_denial(agent, owner, object, task, need, reason, now)
                .await?;
        }
        Ok(decision)
    }

    /// Record a refusal, without content, for the person to see.
    #[allow(clippy::too_many_arguments)]
    async fn log_denial(
        &self,
        agent: &RoxUserIdStr<'static>,
        owner: &RoxUserIdStr<'static>,
        object: &ObjectRef,
        task: Option<Uuid>,
        need: &Need,
        reason: DenyReason,
        decided_at: DateTime<Utc>,
    ) -> Result<(), AccessError> {
        tracing::info!(
            object_kind = object.kind.as_str(),
            need = need.as_str(),
            reason = reason.as_str(),
            "agent object access denied"
        );
        self.repository
            .record_denial(&Denial {
                id: Uuid::now_v7(),
                agent: agent.clone(),
                owner: owner.clone(),
                object: object.clone(),
                need: need.as_str().to_owned(),
                reason,
                task,
                decided_at,
            })
            .await
    }

    /// Set the person's default for an agent and kind. `ReadFragment` needs
    /// a selector, so it is never a default.
    pub async fn set_default(&self, default: &AgentDefault) -> Result<(), AccessError> {
        if default.level == AccessLevel::ReadFragment {
            return Err(invalid("read_fragment cannot be a default"));
        }
        if default.level > AccessLevel::CURRENT_BEHAVIOUR {
            return Err(invalid("a default can only lower what the agent had"));
        }
        self.repository.set_default(default).await
    }

    /// Set the object's standing level for an agent, replacing the kind's
    /// default for that object.
    #[allow(clippy::too_many_arguments)]
    pub async fn set_standing(
        &self,
        agent: RoxUserIdStr<'static>,
        owner: RoxUserIdStr<'static>,
        object: ObjectRef,
        level: AccessLevel,
        fragment: Option<FragmentSelector>,
        external_model: bool,
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<Grant, AccessError> {
        check_object(&object)?;
        let object = object.canonical();
        check_fragment(&object, level, fragment.as_ref())?;
        let now = Utc::now();
        future(expires_at, now)?;
        let grant = Grant {
            id: Uuid::now_v7(),
            agent,
            owner,
            object,
            level,
            fragment,
            external_model,
            task: None,
            request: None,
            created_at: now,
            expires_at,
        };
        self.repository.set_standing(&grant, now).await?;
        Ok(grant)
    }

    /// Revoke one of the person's grants; whether it was live.
    pub async fn revoke(&self, owner: &RoxUserIdStr<'_>, grant: Uuid) -> Result<bool, AccessError> {
        self.repository.revoke(owner, grant, Utc::now()).await
    }

    /// Ask the person for a level on their object, for one of the agent's
    /// own open tasks. An object that is not theirs and one hidden from the
    /// agent are both [`AccessError::NotFound`], so asking tells nothing.
    #[tracing::instrument(
        name = "agent_object_access.request",
        skip_all,
        fields(
            task_id = %new.task,
            object_kind = new.object.kind.as_str(),
            level = new.level.as_str(),
            object_id = tracing::field::Empty,
        )
    )]
    pub async fn request(
        &self,
        new: NewAccessRequest,
        contents: &dyn ObjectContents,
        tasks: &dyn AgentTasks,
    ) -> Result<AccessRequest, AccessError> {
        check_request(&new)?;
        let new = NewAccessRequest {
            object: new.object.canonical(),
            ..new
        };
        if !tasks.works_on(&new.agent, new.task).await? {
            return Err(invalid("not an open task assigned to the agent"));
        }
        let (agent, owner, object) = (&new.agent, &new.owner, &new.object);
        let sees = self
            .check(agent, owner, object, Some(new.task), &Need::Discover)
            .await?;
        if sees != Decision::Allow || contents.metadata(owner, object).await?.is_none() {
            return Err(AccessError::NotFound);
        }
        // Only now is it known to be an id, not other text the agent sent.
        tracing::Span::current().record("object_id", object.id.as_str());
        let fragment_digest = match &new.fragment {
            Some(FragmentSelector::Document { range }) => {
                let text = contents.text(owner, object).await?;
                let text = text.ok_or(AccessError::NotFound)?;
                Some(digest(select(&text, *range)))
            }
            _ => None,
        };
        self.request_at(new, fragment_digest, Utc::now()).await
    }

    /// Read what one of the agent's approved requests opened, for `task`, the
    /// one the agent says it works on. Only the request's own task opens it,
    /// while that is an open task of the agent's; anything else is a logged
    /// refusal.
    #[tracing::instrument(
        name = "agent_object_access.read_requested",
        skip_all,
        fields(
            request_id = %request,
            task_id = %task,
            object_kind = tracing::field::Empty,
            object_id = tracing::field::Empty,
            level = tracing::field::Empty,
            refused = tracing::field::Empty,
            text_bytes = tracing::field::Empty,
        )
    )]
    pub async fn read_requested(
        &self,
        agent: &RoxUserIdStr<'static>,
        request: Uuid,
        task: Uuid,
        contents: &dyn ObjectContents,
        tasks: &dyn AgentTasks,
    ) -> Result<(AccessRequest, Opened), AccessError> {
        let request = self.agent_request(agent, request).await?;
        let span = tracing::Span::current();
        span.record("object_kind", request.object.kind.as_str());
        span.record("object_id", request.object.id.as_str());
        span.record("level", request.level.as_str());
        if request.status != RequestStatus::Approved {
            return Err(AccessError::Conflict);
        }
        let task = tasks.works_on(agent, task).await?.then_some(task);
        self.allow_requested(&request, task).await?;
        let opened = open(&request, contents).await?;
        // Again after the read, which can be slow: a grant revoked meanwhile
        // opens nothing.
        self.allow_requested(&request, task).await?;
        if let Opened::Text(text) = &opened {
            span.record("text_bytes", text.len());
        }
        Ok((request, opened))
    }

    /// Whether an approval for `task` still opens `request`. Not
    /// [`Self::check`]: the object may never have been shared with the agent,
    /// so the agent's standing level must not open it.
    async fn allow_requested(
        &self,
        request: &AccessRequest,
        task: Option<Uuid>,
    ) -> Result<(), AccessError> {
        let (agent, owner, object) = (&request.agent, &request.owner, &request.object);
        let need = need_of(request);
        let Holdings { grants, .. } = self.repository.holdings(agent, owner, object, task).await?;
        // After the read, so no grant counts past its expiry.
        let now = Utc::now();
        match decide_approved(&grants, task, &need, now) {
            Decision::Allow => Ok(()),
            Decision::Deny(reason) => {
                tracing::Span::current().record("refused", reason.as_str());
                self.log_denial(agent, owner, object, task, &need, reason, now)
                    .await?;
                Err(AccessError::Refused(reason))
            }
        }
    }

    async fn request_at(
        &self,
        new: NewAccessRequest,
        fragment_digest: Option<Vec<u8>>,
        now: DateTime<Utc>,
    ) -> Result<AccessRequest, AccessError> {
        let request = AccessRequest {
            id: Uuid::now_v7(),
            agent: new.agent,
            owner: new.owner,
            object: new.object,
            level: new.level,
            fragment: new.fragment,
            external_model: new.external_model,
            task: new.task,
            reason: new.reason,
            fragment_digest,
            status: RequestStatus::Open,
            answered_at: None,
            created_at: now,
            expires_at: now + REQUEST_LIFETIME,
        };
        self.repository.open_request(&request, now).await?;
        Ok(request)
    }

    /// One of the agent's own requests, as of now.
    pub async fn agent_request(
        &self,
        agent: &RoxUserIdStr<'_>,
        request: Uuid,
    ) -> Result<AccessRequest, AccessError> {
        let mut found = self
            .repository
            .request_of_agent(agent, request)
            .await?
            .ok_or(AccessError::NotFound)?;
        found.status = found.status_at(Utc::now());
        Ok(found)
    }

    /// The person's open requests, newest first.
    pub async fn open_requests(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<AccessRequest>, AccessError> {
        self.repository
            .open_requests_for(owner, Utc::now(), limit.clamp(1, 100))
            .await
    }

    /// Answer one of the person's open requests. Approval grants exactly
    /// what was asked, for the request's task only.
    pub async fn answer(
        &self,
        owner: &RoxUserIdStr<'_>,
        request: Uuid,
        answer: Answer,
    ) -> Result<AccessRequest, AccessError> {
        let now = Utc::now();
        if let Answer::Approve { expires_at } = answer {
            future(expires_at, now)?;
        }
        self.repository.answer(owner, request, answer, now).await
    }

    /// The levels the person set for agents; one without a level for a kind
    /// has [`AccessLevel::CURRENT_BEHAVIOUR`].
    pub async fn defaults(
        &self,
        owner: &RoxUserIdStr<'_>,
    ) -> Result<Vec<AgentDefault>, AccessError> {
        self.repository.defaults_of(owner, 500).await
    }

    /// What the person has granted agents and not taken back, newest first.
    pub async fn grants(&self, owner: &RoxUserIdStr<'_>) -> Result<Vec<Grant>, AccessError> {
        self.repository.grants_of(owner, 200).await
    }

    /// The person's logged refusals, newest first.
    pub async fn denials(
        &self,
        owner: &RoxUserIdStr<'_>,
        limit: i64,
    ) -> Result<Vec<Denial>, AccessError> {
        self.repository
            .denials_for(owner, limit.clamp(1, 200))
            .await
    }
}

//! Every policy step around [`crate::policy::decide`]: load what the agent
//! holds, decide, log refusals; validate and answer requests.
use chrono::{DateTime, TimeDelta, Utc};
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

use crate::{
    models::{
        AccessLevel, AccessRequest, AgentDefault, Answer, Decision, Denial, FragmentSelector,
        Grant, MAX_OBJECT_ID, MAX_REASON, Need, ObjectRef, RequestStatus,
    },
    policy::decide,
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

impl<R: AccessRepository> AgentObjectAccess<R> {
    /// Over `repository`.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// May `agent`, working on `task`, do `need` with `owner`'s `object`
    /// now? `task` must come from the agent's verified session, never from
    /// what the agent sent. A refusal is logged without content; when it
    /// cannot be, or storage fails, the error must be treated as a refusal.
    pub async fn check(
        &self,
        agent: &RoxUserIdStr<'static>,
        owner: &RoxUserIdStr<'static>,
        object: &ObjectRef,
        task: Option<Uuid>,
        need: &Need,
    ) -> Result<Decision, AccessError> {
        check_object(object)?;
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
                    decided_at: now,
                })
                .await?;
        }
        Ok(decision)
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

    /// Ask the person for a level on their object, for one task.
    pub async fn request(&self, new: NewAccessRequest) -> Result<AccessRequest, AccessError> {
        self.request_at(new, Utc::now()).await
    }

    async fn request_at(
        &self,
        new: NewAccessRequest,
        now: DateTime<Utc>,
    ) -> Result<AccessRequest, AccessError> {
        check_object(&new.object)?;
        if new.level == AccessLevel::Hidden {
            return Err(invalid("hidden is not something to ask for"));
        }
        check_fragment(&new.object, new.level, new.fragment.as_ref())?;
        let reason_length = new.reason.trim().chars().count();
        if reason_length == 0
            || new.reason.chars().count() > MAX_REASON
            || new.reason.contains('\0')
        {
            return Err(invalid("reason must be 1 to 500 characters"));
        }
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

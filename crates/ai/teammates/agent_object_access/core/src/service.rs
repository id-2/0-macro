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
    ports::{AccessError, AccessRepository},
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
    if length == 0 || length > MAX_OBJECT_ID {
        return Err(invalid("object id must be 1 to 200 characters"));
    }
    Ok(())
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
    /// now? A refusal is logged without content; when it cannot be, or
    /// storage fails, the error must be treated as a refusal.
    pub async fn check(
        &self,
        agent: &RoxUserIdStr<'static>,
        owner: &RoxUserIdStr<'static>,
        object: &ObjectRef,
        task: Option<Uuid>,
        need: &Need,
    ) -> Result<Decision, AccessError> {
        self.check_at(agent, owner, object, task, need, Utc::now())
            .await
    }

    async fn check_at(
        &self,
        agent: &RoxUserIdStr<'static>,
        owner: &RoxUserIdStr<'static>,
        object: &ObjectRef,
        task: Option<Uuid>,
        need: &Need,
        now: DateTime<Utc>,
    ) -> Result<Decision, AccessError> {
        let default = self
            .repository
            .default_for(agent, owner, object.kind)
            .await?;
        let grants = self.repository.grants_on(agent, object).await?;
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
    pub async fn revoke(
        &self,
        owner: &RoxUserIdStr<'_>,
        grant: Uuid,
    ) -> Result<bool, AccessError> {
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
        if reason_length == 0 || new.reason.chars().count() > MAX_REASON {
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
        if let Answer::Approve {
            expires_at: Some(expires_at),
        } = answer
            && expires_at <= now
        {
            return Err(invalid("a grant must expire in the future"));
        }
        self.repository
            .answer(
                owner,
                request,
                answer,
                |asked| match answer {
                    Answer::Approve { expires_at } => Some(Grant {
                        id: Uuid::now_v7(),
                        agent: asked.agent.clone(),
                        owner: asked.owner.clone(),
                        object: asked.object.clone(),
                        level: asked.level,
                        fragment: asked.fragment.clone(),
                        external_model: asked.external_model,
                        task: Some(asked.task),
                        request: Some(asked.id),
                        created_at: now,
                        expires_at,
                    }),
                    Answer::Deny => None,
                },
                now,
            )
            .await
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

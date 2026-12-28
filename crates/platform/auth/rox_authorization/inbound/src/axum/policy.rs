use std::{fmt, marker::PhantomData};

use ::axum::http::StatusCode;
use bot_id::BotId;
use harness_id::HarnessId;

use rox_authorization_core::models::BotAuthentication;
use rox_authorization_core::models::CredentialOrigin;
use rox_authorization_core::models::HarnessAuthentication;
use rox_authorization_core::models::RoxAuthorization;
use rox_authorization_core::models::RoxUserAuthentication;

use super::{ActingEntity, RoxAuthorizationRejection, rejection, status_rejection};

/// An endpoint's authorization policy: which authenticated principals the
/// endpoint admits and the narrowed authorization type its handler receives.
///
/// This trait is sealed because policies are security-relevant and are defined
/// only in this crate.
pub trait AuthorizationPolicy: sealed::Sealed + Send + Sync + 'static {
    /// The narrowed authorization carried by the extractor.
    type Output: Clone + Send + Sync + 'static;

    /// The typed authenticated entity responsible for a request, borrowed from
    /// [`Self::Output`].
    type ActingEntity<'a>: Copy + fmt::Debug + fmt::Display;

    /// Validate an authenticated principal against the policy and narrow it.
    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection>;

    /// Derive the authenticated entity from the narrowed authorization.
    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_>;
}

/// Like [`UserOrInternal`], but refuses an account manager's credential and a
/// scoped agent run's or artifact page's. For endpoints that create
/// credentials, change who can sign in, delete the account, or change its
/// managers: a manager must not be able to outlast its own revocation, and a
/// run or a page must not leave its scope.
pub struct AccountHolderOrInternal;

/// Wraps `Policy` and refuses an account manager's credential (403
/// [`ACCOUNT_MANAGER_REFUSAL`]); every other principal is narrowed by
/// `Policy` as usual. For routes whose effect outlasts the manager's
/// revocation (webhooks, sharing, invites, devices, connectors, bots),
/// moves money, or can't be undone. Handlers behind a domain extractor that
/// already authenticated call [`refuse_account_manager`] instead.
pub struct NotAccountManager<Policy>(PhantomData<fn() -> Policy>);

/// What a route answers an account manager's credential it refuses.
pub const ACCOUNT_MANAGER_REFUSAL: &str = "An account manager cannot do this for the account: it would outlast the manager's access, move money, or can't be undone. Ask the account holder to do it.";

/// Refuses an account manager's credential with 403
/// [`ACCOUNT_MANAGER_REFUSAL`]; any other credential passes. The check
/// [`NotAccountManager`] makes, for handlers whose extractor already
/// authenticated the user.
pub fn refuse_account_manager(
    user: &RoxUserAuthentication,
) -> Result<(), RoxAuthorizationRejection> {
    match user.account_manager() {
        Some(_) => Err(account_manager_refusal()),
        None => Ok(()),
    }
}

/// [`refuse_account_manager`] for a principal of any kind, for handlers that
/// hold the unnarrowed [`RoxAuthorization`] (an [`AnyPrincipal`]
/// extractor) and refuse a manager only for some requests.
pub fn refuse_account_manager_principal(
    authorization: &RoxAuthorization,
) -> Result<(), RoxAuthorizationRejection> {
    match authorization.account_manager() {
        Some(_) => Err(account_manager_refusal()),
        None => Ok(()),
    }
}

fn account_manager_refusal() -> RoxAuthorizationRejection {
    status_rejection(StatusCode::FORBIDDEN, ACCOUNT_MANAGER_REFUSAL)
}

/// Admits directly authenticated users and internal services acting for a user.
pub struct UserOrInternal;

/// Admits directly authenticated users and all internal services.
pub struct UserOrInternalService;

/// Admits any principal with a verified acting user.
pub struct ActingUser;

/// Admits only directly authenticated users.
pub struct UserOnly;

/// Admits directly authenticated users and authenticated bots.
pub struct UserOrBot;

/// Admits only authenticated bots.
pub struct BotOnly;

/// Admits only authenticated harnesses.
pub struct HarnessOnly;

/// Admits directly authenticated users, bots, and harnesses.
pub struct UserBotOrHarness;

/// Admits only authenticated internal services.
pub struct InternalOnly;

/// Admits every authenticated principal.
pub struct AnyPrincipal;

/// The credential kind that established a [`UserOrInternal`] acting user.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UserOrInternalCaller {
    /// The user authenticated directly.
    User,
    /// An internal service acted for the user.
    Internal,
}

/// A guaranteed acting user, established by direct user or internal credentials.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct UserOrInternalAuthorization {
    /// The verified acting user.
    pub user: RoxUserAuthentication,
    /// How the acting user was established.
    pub caller: UserOrInternalCaller,
}

/// A user or internal service; internal callers need not act for a user.
///
/// This is the policy output for receipt-minting infrastructure that must keep
/// supporting identityless internal callers and must itself decide what an
/// absent user means.
#[derive(Clone, Debug)]
pub enum UserOrInternalServiceAuthorization {
    /// A directly authenticated user.
    User(RoxUserAuthentication),
    /// An internal service, optionally acting for a user.
    Internal(Option<RoxUserAuthentication>),
}

impl UserOrInternalServiceAuthorization {
    /// Return the authenticated or verified user the caller acts for, if any.
    pub fn acting_user(&self) -> Option<&RoxUserAuthentication> {
        match self {
            Self::User(user) => Some(user),
            Self::Internal(user) => user.as_ref(),
        }
    }

    /// Return whether the caller is an internal service.
    pub fn is_internal(&self) -> bool {
        matches!(self, Self::Internal(_))
    }
}

/// A directly authenticated user or bot.
#[derive(Clone, Debug)]
pub enum UserOrBotAuthorization {
    /// A directly authenticated user.
    User(RoxUserAuthentication),
    /// An authenticated bot, optionally acting for a user.
    Bot(BotAuthentication),
}

impl UserOrBotAuthorization {
    /// Return the authenticated or verified user the caller acts for, if any.
    pub fn acting_user(&self) -> Option<&RoxUserAuthentication> {
        match self {
            Self::User(user) => Some(user),
            Self::Bot(bot) => bot.acting_user.as_ref(),
        }
    }

    /// Return whether the caller is a bot.
    pub fn is_bot(&self) -> bool {
        matches!(self, Self::Bot(_))
    }
}

/// A directly authenticated user, bot, or harness.
#[derive(Clone, Debug)]
pub enum UserBotOrHarnessAuthorization {
    /// A directly authenticated user.
    User(RoxUserAuthentication),
    /// An authenticated bot, optionally acting for a user.
    Bot(BotAuthentication),
    /// An authenticated harness, acting for its verified user.
    Harness(HarnessAuthentication),
}

impl UserBotOrHarnessAuthorization {
    /// Return the authenticated or verified user the caller acts for, if any.
    pub fn acting_user(&self) -> Option<&RoxUserAuthentication> {
        match self {
            Self::User(user) => Some(user),
            Self::Bot(bot) => bot.acting_user.as_ref(),
            Self::Harness(harness) => Some(&harness.acting_user),
        }
    }
}

/// Acting entity for policies that admit users, bots, and harnesses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UserBotOrHarnessEntity<'a> {
    /// A directly authenticated Macro user.
    User(&'a str),
    /// An authenticated bot.
    Bot(BotId),
    /// An authenticated harness.
    Harness(HarnessId),
}

impl fmt::Display for UserBotOrHarnessEntity<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(user_id) => formatter.write_str(user_id),
            Self::Bot(bot_id) => bot_id.fmt(formatter),
            Self::Harness(harness_id) => harness_id.fmt(formatter),
        }
    }
}

/// Any principal narrowed to its verified acting user.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ActingUserAuthorization {
    /// The full authenticating principal.
    pub principal: RoxAuthorization,
    /// The verified acting user.
    pub user: RoxUserAuthentication,
}

/// An internal service caller.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct InternalAuthorization {
    /// The acting user verified from identity headers, if one was supplied or
    /// configured as the internal default.
    pub acting_user: Option<RoxUserAuthentication>,
}

/// Acting entity for policies that admit users and internal services.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UserOrInternalEntity<'a> {
    /// A directly authenticated Macro user.
    User(&'a str),
    /// An authenticated internal service.
    Internal,
}

impl fmt::Display for UserOrInternalEntity<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(user_id) => formatter.write_str(user_id),
            Self::Internal => formatter.write_str("internal"),
        }
    }
}

/// Acting entity for policies that admit users and bots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UserOrBotEntity<'a> {
    /// A directly authenticated Macro user.
    User(&'a str),
    /// An authenticated bot.
    Bot(BotId),
}

impl fmt::Display for UserOrBotEntity<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(user_id) => formatter.write_str(user_id),
            Self::Bot(bot_id) => bot_id.fmt(formatter),
        }
    }
}

/// Acting entity for internal-only endpoints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InternalEntity;

impl fmt::Display for InternalEntity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("internal")
    }
}

impl AuthorizationPolicy for UserOrInternal {
    type Output = UserOrInternalAuthorization;
    type ActingEntity<'a> = UserOrInternalEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::User(user) => Ok(UserOrInternalAuthorization {
                user,
                caller: UserOrInternalCaller::User,
            }),
            RoxAuthorization::Internal(Some(user)) => Ok(UserOrInternalAuthorization {
                user,
                caller: UserOrInternalCaller::Internal,
            }),
            RoxAuthorization::Internal(None) => Err(rejection("unauthorized")),
            RoxAuthorization::Bot(_) | RoxAuthorization::Harness(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        match output.caller {
            UserOrInternalCaller::User => {
                UserOrInternalEntity::User(output.user.rox_user_id.as_ref())
            }
            UserOrInternalCaller::Internal => UserOrInternalEntity::Internal,
        }
    }
}

impl AuthorizationPolicy for AccountHolderOrInternal {
    type Output = UserOrInternalAuthorization;
    type ActingEntity<'a> = UserOrInternalEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        if let RoxAuthorization::User(user) = &authorization
            && matches!(
                user.origin,
                CredentialOrigin::AccountManager(_) | CredentialOrigin::ScopedMacroApiJwt
            )
        {
            return Err(forbidden());
        }

        UserOrInternal::narrow(authorization)
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        UserOrInternal::acting_entity(output)
    }
}

impl<Policy: AuthorizationPolicy> AuthorizationPolicy for NotAccountManager<Policy> {
    type Output = Policy::Output;
    type ActingEntity<'a> = Policy::ActingEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        refuse_account_manager_principal(&authorization)?;
        Policy::narrow(authorization)
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        Policy::acting_entity(output)
    }
}

impl AuthorizationPolicy for UserOrInternalService {
    type Output = UserOrInternalServiceAuthorization;
    type ActingEntity<'a> = UserOrInternalEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::User(user) => Ok(UserOrInternalServiceAuthorization::User(user)),
            RoxAuthorization::Internal(user) => {
                Ok(UserOrInternalServiceAuthorization::Internal(user))
            }
            RoxAuthorization::Bot(_) | RoxAuthorization::Harness(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        match output {
            UserOrInternalServiceAuthorization::User(user) => {
                UserOrInternalEntity::User(user.rox_user_id.as_ref())
            }
            UserOrInternalServiceAuthorization::Internal(_) => UserOrInternalEntity::Internal,
        }
    }
}

impl AuthorizationPolicy for ActingUser {
    type Output = ActingUserAuthorization;
    type ActingEntity<'a> = ActingEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        let user = authorization
            .acting_user()
            .cloned()
            .ok_or_else(|| rejection("unauthorized"))?;

        Ok(ActingUserAuthorization {
            principal: authorization,
            user,
        })
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        ActingEntity::from(&output.principal)
    }
}

impl AuthorizationPolicy for UserOnly {
    type Output = RoxUserAuthentication;
    type ActingEntity<'a> = &'a str;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::User(user) => Ok(user),
            RoxAuthorization::Bot(_)
            | RoxAuthorization::Harness(_)
            | RoxAuthorization::Internal(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        output.rox_user_id.as_ref()
    }
}

impl AuthorizationPolicy for UserOrBot {
    type Output = UserOrBotAuthorization;
    type ActingEntity<'a> = UserOrBotEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::User(user) => Ok(UserOrBotAuthorization::User(user)),
            RoxAuthorization::Bot(bot) => Ok(UserOrBotAuthorization::Bot(bot)),
            RoxAuthorization::Harness(_) | RoxAuthorization::Internal(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        match output {
            UserOrBotAuthorization::User(user) => UserOrBotEntity::User(user.rox_user_id.as_ref()),
            UserOrBotAuthorization::Bot(bot) => UserOrBotEntity::Bot(bot.bot_id),
        }
    }
}

impl AuthorizationPolicy for BotOnly {
    type Output = BotAuthentication;
    type ActingEntity<'a> = BotId;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::Bot(bot) => Ok(bot),
            RoxAuthorization::User(_)
            | RoxAuthorization::Harness(_)
            | RoxAuthorization::Internal(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        output.bot_id
    }
}

impl AuthorizationPolicy for HarnessOnly {
    type Output = HarnessAuthentication;
    type ActingEntity<'a> = HarnessId;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::Harness(harness) => Ok(harness),
            RoxAuthorization::User(_)
            | RoxAuthorization::Bot(_)
            | RoxAuthorization::Internal(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        output.harness_id
    }
}

impl AuthorizationPolicy for UserBotOrHarness {
    type Output = UserBotOrHarnessAuthorization;
    type ActingEntity<'a> = UserBotOrHarnessEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::User(user) => Ok(UserBotOrHarnessAuthorization::User(user)),
            RoxAuthorization::Bot(bot) => Ok(UserBotOrHarnessAuthorization::Bot(bot)),
            RoxAuthorization::Harness(harness) => {
                Ok(UserBotOrHarnessAuthorization::Harness(harness))
            }
            RoxAuthorization::Internal(_) => Err(forbidden()),
        }
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        match output {
            UserBotOrHarnessAuthorization::User(user) => {
                UserBotOrHarnessEntity::User(user.rox_user_id.as_ref())
            }
            UserBotOrHarnessAuthorization::Bot(bot) => UserBotOrHarnessEntity::Bot(bot.bot_id),
            UserBotOrHarnessAuthorization::Harness(harness) => {
                UserBotOrHarnessEntity::Harness(harness.harness_id)
            }
        }
    }
}

impl AuthorizationPolicy for InternalOnly {
    type Output = InternalAuthorization;
    type ActingEntity<'a> = InternalEntity;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        match authorization {
            RoxAuthorization::Internal(acting_user) => Ok(InternalAuthorization { acting_user }),
            RoxAuthorization::User(_) | RoxAuthorization::Bot(_) | RoxAuthorization::Harness(_) => {
                Err(forbidden())
            }
        }
    }

    fn acting_entity(_output: &Self::Output) -> Self::ActingEntity<'_> {
        InternalEntity
    }
}

impl AuthorizationPolicy for AnyPrincipal {
    type Output = RoxAuthorization;
    type ActingEntity<'a> = ActingEntity<'a>;

    fn narrow(authorization: RoxAuthorization) -> Result<Self::Output, RoxAuthorizationRejection> {
        Ok(authorization)
    }

    fn acting_entity(output: &Self::Output) -> Self::ActingEntity<'_> {
        ActingEntity::from(output)
    }
}

fn forbidden() -> RoxAuthorizationRejection {
    status_rejection(StatusCode::FORBIDDEN, "forbidden")
}

mod sealed {
    pub trait Sealed {}

    impl Sealed for super::UserOrInternal {}
    impl Sealed for super::AccountHolderOrInternal {}
    impl Sealed for super::UserOrInternalService {}
    impl Sealed for super::ActingUser {}
    impl Sealed for super::UserOnly {}
    impl Sealed for super::UserOrBot {}
    impl Sealed for super::BotOnly {}
    impl Sealed for super::HarnessOnly {}
    impl Sealed for super::UserBotOrHarness {}
    impl Sealed for super::InternalOnly {}
    impl Sealed for super::AnyPrincipal {}
    impl<Policy: super::AuthorizationPolicy> Sealed for super::NotAccountManager<Policy> {}
}

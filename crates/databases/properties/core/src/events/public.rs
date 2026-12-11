//! The public projection of `macro.properties` events: thin payloads that
//! name what changed; entity property values travel because whoever can see
//! the entity can read them.

use activity_core::Actor;
use chrono::{DateTime, Utc};
use rox_event_broker_core::access::EntityType as RoxEntityType;
use rox_user_id::user_id::RoxUserIdStr;
use properties_types::EntityType;
use properties_types::service::property_value::PropertyValue;
use serde::Serialize;
use uuid::Uuid;

/// The Macro entity a property belongs to, as the public and access
/// vocabulary names it. `None` for entity types with no accessor list
/// (calendar events and users), whose property events stay internal.
pub(crate) fn public_entity_type(entity_type: EntityType) -> Option<RoxEntityType> {
    match entity_type {
        EntityType::CallRecord => Some(RoxEntityType::Call),
        EntityType::Channel => Some(RoxEntityType::Channel),
        EntityType::Chat => Some(RoxEntityType::Chat),
        EntityType::Company => Some(RoxEntityType::CrmCompany),
        EntityType::Contact => Some(RoxEntityType::CrmContact),
        EntityType::DatabaseRow => Some(RoxEntityType::DatabaseRow),
        // Tasks are documents.
        EntityType::Document | EntityType::Task => Some(RoxEntityType::Document),
        EntityType::Initiative => Some(RoxEntityType::Initiative),
        EntityType::Project => Some(RoxEntityType::Project),
        EntityType::Thread => Some(RoxEntityType::EmailThread),
        EntityType::CalendarEvent | EntityType::User => None,
    }
}

/// The principal that acted, from the attributed actor or, on events
/// published before attribution, the authenticated user.
pub(crate) fn acting(
    actor: Option<&Actor<'static>>,
    actor_user_id: Option<&RoxUserIdStr<'static>>,
) -> Option<Actor<'static>> {
    actor
        .cloned()
        .or_else(|| actor_user_id.cloned().map(Actor::new_from_user))
}

/// Public payload of `entity_property.updated`: which property of which
/// entity changed, by whom, from what to what. Property values are small
/// structured data that whoever can see the entity can read.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
pub struct PublicEntityPropertyUpdated {
    /// The entity-property row.
    pub entity_property_id: Uuid,
    /// Type of the entity carrying the property.
    pub entity_type: RoxEntityType,
    /// The entity carrying the property.
    pub entity_id: String,
    /// The property definition whose value changed.
    pub property_definition_id: Uuid,
    /// Who changed it, when attributable.
    #[schema(value_type = Option<String>)]
    pub actor: Option<Actor<'static>>,
    /// The user the actor acted for, when different from the actor.
    #[schema(value_type = Option<String>)]
    pub on_behalf_of: Option<RoxUserIdStr<'static>>,
    /// The value after the change; `None` when cleared without removing the
    /// row.
    pub value: Option<PropertyValue>,
    /// The value before the change; `None` when newly attached or not
    /// captured.
    pub previous_value: Option<PropertyValue>,
    /// When the value changed.
    pub updated_at: DateTime<Utc>,
}

/// Public payload of `entity_properties.cleared`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct PublicEntityPropertiesCleared {
    /// Type of the entity whose properties were cleared.
    pub entity_type: RoxEntityType,
    /// The entity whose properties were cleared.
    pub entity_id: String,
    /// Who cleared them, when attributable.
    #[schema(value_type = Option<String>)]
    pub actor: Option<Actor<'static>>,
    /// The user the actor acted for, when different from the actor.
    #[schema(value_type = Option<String>)]
    pub on_behalf_of: Option<RoxUserIdStr<'static>>,
}

/// The public projection of
/// [`PropertyTopicEvent`](super::PropertyTopicEvent), delivered under the
/// same event names.
#[derive(Debug, Clone, PartialEq, Serialize, utoipa::ToSchema)]
#[serde(tag = "event_type", content = "metadata")]
pub enum PropertyPublicEvent {
    /// A property value on an entity was set or changed.
    #[serde(rename = "entity_property.updated")]
    EntityPropertyUpdated(PublicEntityPropertyUpdated),
    /// Every property value on an entity was removed.
    #[serde(rename = "entity_properties.cleared")]
    EntityPropertiesCleared(PublicEntityPropertiesCleared),
    /// A property definition was created.
    #[serde(rename = "property.created")]
    PropertyCreated(super::definitions::PublicPropertyCreated),
    /// A property definition was deleted.
    #[serde(rename = "property.deleted")]
    PropertyDeleted(super::definitions::PublicPropertyDeleted),
    /// An option was added to a property definition.
    #[serde(rename = "property_option.created")]
    OptionCreated(super::definitions::PublicPropertyOption),
    /// A property option changed.
    #[serde(rename = "property_option.updated")]
    OptionUpdated(super::definitions::PublicPropertyOption),
    /// A property option was deleted.
    #[serde(rename = "property_option.deleted")]
    OptionDeleted(super::definitions::PublicPropertyOptionDeleted),
}

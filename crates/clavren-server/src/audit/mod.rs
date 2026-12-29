/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 19:43:36.274628
+ Revised: 	2026/12/29 12:43:01.109219
*/

//! The audit log: who did what to which entity, when, from where. Entries never hold keys,
//! passwords, codes, tokens, or customers' names and emails; entities are referred to by ID.

mod action;
mod routes;

use std::net::IpAddr;

pub use action::{AuditAction, actions_about, entity_type_of};
pub use routes::routes;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgExecutor;
use uuid::Uuid;

pub struct AuditEntry {
    /// `None` for actions without a signed-in admin (the CLI, a failed login, an application).
    pub admin_user_id: Option<Uuid>,
    /// The kind of record follows from the action ([`AuditAction::entity_type`]).
    pub action: AuditAction,
    pub entity_id: Option<Uuid>,
    pub metadata: Value,
    pub ip_address: Option<IpAddr>,
    pub at: DateTime<Utc>,
    /// The admin's API token it was done with; the log keeps its name, which outlives it.
    pub api_token: Option<Uuid>,
}

/// Who did something, from where, and when: a signed-in admin through the API, or the server
/// itself (a paid purchase issuing its keys), which has neither an admin nor an address.
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub admin_id: Option<Uuid>,
    pub ip: Option<IpAddr>,
    pub at: DateTime<Utc>,
    /// The API token the admin's program used, if one did it.
    pub api_token: Option<Uuid>,
}

impl Actor {
    /// The signed-in admin `admin_id`, from `ip`.
    pub fn admin(admin_id: Uuid, ip: IpAddr, at: DateTime<Utc>) -> Self {
        Self { admin_id: Some(admin_id), ip: Some(ip), at, api_token: None }
    }

    /// The same admin, by way of one of their API tokens.
    pub fn through(self, api_token: Uuid) -> Self {
        Self { api_token: Some(api_token), ..self }
    }

    /// The server's own work, on nobody's request.
    pub fn system(at: DateTime<Utc>) -> Self {
        Self { admin_id: None, ip: None, at, api_token: None }
    }
}

impl AuditEntry {
    /// `actor` did `action` to the record with ID `entity_id`.
    pub fn by(actor: &Actor, action: AuditAction, entity_id: Uuid) -> Self {
        Self {
            admin_user_id: actor.admin_id,
            action,
            entity_id: Some(entity_id),
            metadata: Value::Object(serde_json::Map::new()),
            ip_address: actor.ip,
            at: actor.at,
            api_token: actor.api_token,
        }
    }

    /// `actor` did `action` to something that has no ID, such as the server itself.
    pub fn by_without_id(actor: &Actor, action: AuditAction) -> Self {
        Self { entity_id: None, ..Self::by(actor, action, Uuid::nil()) }
    }

    /// Something that happened to an admin account. `actor` is the signed-in admin who did it
    /// (`None` for the CLI or a failed login), `subject` the account, when known.
    pub fn admin_account(
        action: AuditAction,
        actor: Option<Uuid>,
        subject: Option<Uuid>,
        ip_address: Option<IpAddr>,
        at: DateTime<Utc>,
    ) -> Self {
        Self {
            admin_user_id: actor,
            action,
            entity_id: subject,
            metadata: Value::Object(serde_json::Map::new()),
            ip_address,
            at,
            api_token: None,
        }
    }

    /// Something an application did (an activation, a refused check), from `ip`.
    pub fn by_application(action: AuditAction, entity_id: Uuid, ip: IpAddr, at: DateTime<Utc>) -> Self {
        Self {
            admin_user_id: None,
            action,
            entity_id: Some(entity_id),
            metadata: Value::Object(serde_json::Map::new()),
            ip_address: Some(ip),
            at,
            api_token: None,
        }
    }

    pub fn with_metadata(self, metadata: Value) -> Self {
        Self { metadata, ..self }
    }
}

pub async fn record(executor: impl PgExecutor<'_>, entry: AuditEntry) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_logs (id, admin_user_id, action, entity_id, metadata, ip_address, created_at)
         VALUES ($1, $2, $3, $4, $5 || (CASE WHEN $8::uuid IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('api_token',
                     (SELECT name FROM admin_api_tokens WHERE id = $8)) END), $6::inet, $7)",
    )
    .bind(Uuid::now_v7())
    .bind(entry.admin_user_id)
    .bind(entry.action.as_str())
    .bind(entry.entity_id)
    .bind(entry.metadata)
    .bind(entry.ip_address.map(|ip| ip.to_string()))
    .bind(entry.at)
    .bind(entry.api_token)
    .execute(executor)
    .await?;
    Ok(())
}

/// One entry per ID, all in one statement: bulk actions audit every item they touch.
pub async fn record_for_each(
    executor: impl PgExecutor<'_>,
    actor: &Actor,
    action: AuditAction,
    entity_ids: &[Uuid],
    metadata: Value,
) -> Result<(), sqlx::Error> {
    let entry_ids: Vec<Uuid> = entity_ids.iter().map(|_| Uuid::now_v7()).collect();
    sqlx::query(
        "INSERT INTO audit_logs (id, admin_user_id, action, entity_id, metadata, ip_address, created_at)
         SELECT entry_id, $3, $4, entity_id, $5 || (CASE WHEN $8::uuid IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('api_token',
                     (SELECT name FROM admin_api_tokens WHERE id = $8)) END), $6::inet, $7
         FROM unnest($1::uuid[], $2::uuid[]) AS items (entry_id, entity_id)",
    )
    .bind(entry_ids)
    .bind(entity_ids)
    .bind(actor.admin_id)
    .bind(action.as_str())
    .bind(metadata)
    .bind(actor.ip.map(|ip| ip.to_string()))
    .bind(actor.at)
    .bind(actor.api_token)
    .execute(executor)
    .await?;
    Ok(())
}

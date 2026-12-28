/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:49.200221
+ Revised: 	2026/12/29 00:30:05.925434
*/

//! Every action the audit log records, and the kind of record each one is about. The kind isn't
//! stored: it follows from the action (an action is always about the same kind of record), so
//! storing it next to the action would break BCNF. It is worked out here, in one place, for the
//! API and the filter.

macro_rules! actions {
    ($($variant:ident => $name:literal, $entity:literal;)+) => {
        /// One audited action.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum AuditAction {
            $($variant,)+
        }

        impl AuditAction {
            pub const ALL: &[AuditAction] = &[$(AuditAction::$variant,)+];

            /// The name stored in `audit_logs.action`.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(AuditAction::$variant => $name,)+
                }
            }

            /// The kind of record the action is about.
            pub fn entity_type(self) -> &'static str {
                match self {
                    $(AuditAction::$variant => $entity,)+
                }
            }
        }
    };
}

actions! {
    ActivationCreated => "activation.created", "activation";
    CheckRefused => "check.refused", "activation";
    AdminCreated => "admin.created", "admin_user";
    AdminDisabled => "admin.disabled", "admin_user";
    AdminEnabled => "admin.enabled", "admin_user";
    AdminLogin => "admin.login", "admin_user";
    AdminLoginFailed => "admin.login_failed", "admin_user";
    AdminLogout => "admin.logout", "admin_user";
    AdminPasswordChanged => "admin.password_changed", "admin_user";
    AdminPasswordReset => "admin.password_reset", "admin_user";
    AdminRecoveryCodesRegenerated => "admin.recovery_codes_regenerated", "admin_user";
    AdminSessionsRevoked => "admin.sessions_revoked", "admin_user";
    AdminTotpChanged => "admin.totp_changed", "admin_user";
    ApiTokenCreated => "api_token.created", "api_token";
    ApiTokenRevoked => "api_token.revoked", "api_token";
    ApplicationApproved => "application.approved", "application";
    ApplicationCreated => "application.created", "application";
    ApplicationDeleted => "application.deleted", "application";
    ApplicationKeyCollected => "application.key_collected", "application";
    ApplicationRejected => "application.rejected", "application";
    CustomerCreated => "customer.created", "customer";
    CustomerDeleted => "customer.deleted", "customer";
    CustomerUpdated => "customer.updated", "customer";
    DeviceInvited => "device.invited", "device";
    DevicePaired => "device.paired", "device";
    DeviceRefused => "device.refused", "device";
    DeviceRemoved => "device.removed", "device";
    DeviceRenamed => "device.renamed", "device";
    LicenceDeleted => "licence.deleted", "licence";
    LicenceExported => "licence.exported", "licence";
    LicenceIssued => "licence.issued", "licence";
    LicenceKeyRevealed => "licence.key_revealed", "licence";
    LicenceMessageCopied => "licence.message_copied", "licence";
    LicenceReset => "licence.reset", "licence";
    LicenceRevoked => "licence.revoked", "licence";
    LicenceUpdated => "licence.updated", "licence";
    ProductCreated => "product.created", "product";
    ProductDeleted => "product.deleted", "product";
    ProductUpdated => "product.updated", "product";
    PurchaseCreated => "purchase.created", "purchase";
    PurchaseDisputed => "purchase.disputed", "purchase";
    PurchaseEnded => "purchase.ended", "purchase";
    PurchaseKeysCollected => "purchase.keys_collected", "purchase";
    PurchasePaid => "purchase.paid", "purchase";
    PurchaseRefunded => "purchase.refunded", "purchase";
    ServerUpdateRequested => "server.update_requested", "server";
}

/// What an entry of an action unknown to this version (written by a newer one, before a
/// downgrade) is shown as.
pub const UNKNOWN_ENTITY: &str = "unknown";

/// The kind of record a stored action is about; `None` for an action this version doesn't know.
pub fn entity_type_of(action: &str) -> Option<&'static str> {
    AuditAction::ALL.iter().find(|known| known.as_str() == action).map(|known| known.entity_type())
}

/// Every action about `entity_type`: the filter by record type, as a filter by action.
pub fn actions_about(entity_type: &str) -> Vec<&'static str> {
    AuditAction::ALL.iter().filter(|action| action.entity_type() == entity_type).map(|action| action.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_lead_with_their_family() {
        let mut names: Vec<&str> = AuditAction::ALL.iter().map(|action| action.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), AuditAction::ALL.len());
        assert!(
            names
                .iter()
                .all(|name| name.split_once('.').is_some_and(|(family, rest)| !family.is_empty() && !rest.is_empty()))
        );
    }

    #[test]
    fn a_stored_action_gives_its_record_type() {
        assert_eq!(entity_type_of("licence.issued"), Some("licence"));
        assert_eq!(entity_type_of("check.refused"), Some("activation"));
        assert_eq!(entity_type_of("admin.login"), Some("admin_user"));
        assert_eq!(entity_type_of("licence.teleported"), None);
    }

    #[test]
    fn a_record_type_filter_is_its_list_of_actions() {
        assert_eq!(actions_about("activation"), ["activation.created", "check.refused"]);
        assert_eq!(actions_about("server"), ["server.update_requested"]);
        assert!(actions_about("unknown").is_empty());
    }
}

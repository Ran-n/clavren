-- Puts the stored record type back, filled from the same mapping as audit/action.rs (a test
-- checks the two list the same actions).
DROP INDEX audit_logs_entity;
ALTER TABLE audit_logs ADD COLUMN entity_type TEXT;
UPDATE audit_logs SET entity_type = CASE action
        WHEN 'activation.created' THEN 'activation'
        WHEN 'check.refused' THEN 'activation'
        WHEN 'admin.created' THEN 'admin_user'
        WHEN 'admin.disabled' THEN 'admin_user'
        WHEN 'admin.enabled' THEN 'admin_user'
        WHEN 'admin.login' THEN 'admin_user'
        WHEN 'admin.login_failed' THEN 'admin_user'
        WHEN 'admin.logout' THEN 'admin_user'
        WHEN 'admin.password_changed' THEN 'admin_user'
        WHEN 'admin.password_reset' THEN 'admin_user'
        WHEN 'admin.recovery_codes_regenerated' THEN 'admin_user'
        WHEN 'admin.sessions_revoked' THEN 'admin_user'
        WHEN 'admin.totp_changed' THEN 'admin_user'
        WHEN 'application.approved' THEN 'application'
        WHEN 'application.created' THEN 'application'
        WHEN 'application.deleted' THEN 'application'
        WHEN 'application.key_collected' THEN 'application'
        WHEN 'application.rejected' THEN 'application'
        WHEN 'customer.created' THEN 'customer'
        WHEN 'customer.deleted' THEN 'customer'
        WHEN 'customer.updated' THEN 'customer'
        WHEN 'licence.deleted' THEN 'licence'
        WHEN 'licence.exported' THEN 'licence'
        WHEN 'licence.issued' THEN 'licence'
        WHEN 'licence.key_revealed' THEN 'licence'
        WHEN 'licence.message_copied' THEN 'licence'
        WHEN 'licence.reset' THEN 'licence'
        WHEN 'licence.revoked' THEN 'licence'
        WHEN 'licence.updated' THEN 'licence'
        WHEN 'product.created' THEN 'product'
        WHEN 'product.deleted' THEN 'product'
        WHEN 'product.updated' THEN 'product'
        WHEN 'purchase.created' THEN 'purchase'
        WHEN 'purchase.disputed' THEN 'purchase'
        WHEN 'purchase.ended' THEN 'purchase'
        WHEN 'purchase.keys_collected' THEN 'purchase'
        WHEN 'purchase.paid' THEN 'purchase'
        WHEN 'purchase.refunded' THEN 'purchase'
        WHEN 'server.update_requested' THEN 'server'
        ELSE 'unknown'
    END;
ALTER TABLE audit_logs
    ALTER COLUMN entity_type SET NOT NULL,
    ADD CONSTRAINT audit_logs_entity_type_check CHECK (length(entity_type) BETWEEN 1 AND 100);
CREATE INDEX audit_logs_entity ON audit_logs (entity_type, entity_id);

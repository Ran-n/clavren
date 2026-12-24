-- The record type an audit entry is about follows from its action (licence.issued is always about
-- a licence), so storing it broke BCNF: it is worked out in code (audit/action.rs) instead.
DROP INDEX audit_logs_entity;
ALTER TABLE audit_logs DROP COLUMN entity_type;
CREATE INDEX audit_logs_entity ON audit_logs (entity_id);

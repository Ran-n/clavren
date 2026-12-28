DROP INDEX purchases_open_disputes;
DROP INDEX purchases_paid_at;
-- A device's sessions go: without the column they would live as long as a password's.
DELETE FROM admin_sessions WHERE device_id IS NOT NULL;
DROP INDEX admin_sessions_device;
ALTER TABLE admin_sessions DROP CONSTRAINT admin_sessions_device, DROP COLUMN device_id;
DROP TABLE admin_device_challenges;
DROP TABLE admin_device_invites;
DROP TABLE admin_devices;

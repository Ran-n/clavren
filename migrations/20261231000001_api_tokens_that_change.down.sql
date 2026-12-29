-- The version before would take these for tokens that only read, and show them as such.
DELETE FROM admin_api_tokens WHERE makes_changes;
ALTER TABLE admin_api_tokens
    DROP CONSTRAINT admin_api_tokens_changes_see_people,
    DROP COLUMN makes_changes;

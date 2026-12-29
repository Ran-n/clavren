-- An API token may be made to change things too: products, licences, customers, activations and
-- applications, never the admin's account. Its answers name people, so it always sees personal data.
ALTER TABLE admin_api_tokens
    ADD COLUMN makes_changes BOOLEAN NOT NULL DEFAULT FALSE,
    ADD CONSTRAINT admin_api_tokens_changes_see_people CHECK (reads_personal_data OR NOT makes_changes);
ALTER TABLE admin_api_tokens ALTER COLUMN makes_changes DROP DEFAULT;

-- API tokens: what a program of the admin's (the MCP server) reads the admin API with. A token only
-- reads, and only a few lists; Clavren keeps its BLAKE3 hash.
CREATE TABLE admin_api_tokens (
    id UUID PRIMARY KEY,
    admin_user_id UUID NOT NULL REFERENCES admin_users (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    token_hash BYTEA NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    -- whether it may see customers' and applicants' names, emails and notes, and computers' names
    reads_personal_data BOOLEAN NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    last_used_at TIMESTAMPTZ NULL
);
CREATE INDEX admin_api_tokens_admin ON admin_api_tokens (admin_user_id);

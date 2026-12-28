-- Paired devices: the admin app signs in with a key the device holds in its secure hardware, instead
-- of a password. Clavren keeps the public half and the BLAKE3 hash of the device's alert token.
--
-- The key's algorithm isn't stored: the public key (DER SubjectPublicKeyInfo) names it, and a column
-- beside it would be a copy, which BCNF rules out. The two lengths are the only ones accepted: ECDSA
-- P-256 (91 bytes) and RSA 2048 (294).
CREATE TABLE admin_devices (
    id UUID PRIMARY KEY,
    admin_user_id UUID NOT NULL REFERENCES admin_users (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    platform TEXT NOT NULL CHECK (platform ~ '^[a-z0-9_-]{1,32}$'),
    public_key BYTEA NOT NULL CHECK (length(public_key) IN (91, 294)),
    alert_token_hash BYTEA NOT NULL UNIQUE CHECK (length(alert_token_hash) = 32),
    created_at TIMESTAMPTZ NOT NULL,
    last_used_at TIMESTAMPTZ NULL,
    -- what admin_sessions refers to, so a device's session is always its own admin's
    UNIQUE (id, admin_user_id)
);
CREATE INDEX admin_devices_admin ON admin_devices (admin_user_id);

-- One live invite per admin: a new one replaces it, and pairing deletes it.
CREATE TABLE admin_device_invites (
    admin_user_id UUID PRIMARY KEY REFERENCES admin_users (id) ON DELETE CASCADE,
    code_hash BYTEA NOT NULL UNIQUE CHECK (length(code_hash) = 32),
    expires_at TIMESTAMPTZ NOT NULL
);

-- What a device signs to open a session; deleted when used. `device_id` is the ID that was asked for,
-- on purpose without a foreign key: an unknown device gets a challenge too, with the same work, so
-- neither the answer nor its timing says whether a device exists.
CREATE TABLE admin_device_challenges (
    challenge_hash BYTEA PRIMARY KEY CHECK (length(challenge_hash) = 32),
    device_id UUID NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX admin_device_challenges_expires_at ON admin_device_challenges (expires_at);

-- The device that opened the session; NULL for a password sign-in. Removing the device deletes it.
ALTER TABLE admin_sessions
    ADD COLUMN device_id UUID NULL,
    ADD CONSTRAINT admin_sessions_device FOREIGN KEY (device_id, admin_user_id)
        REFERENCES admin_devices (id, admin_user_id) ON DELETE CASCADE;
CREATE INDEX admin_sessions_device ON admin_sessions (device_id) WHERE device_id IS NOT NULL;

-- The devices ask every few minutes for the newest sales and the open disputes.
CREATE INDEX purchases_paid_at ON purchases (paid_at) WHERE paid_at IS NOT NULL;
CREATE INDEX purchases_open_disputes ON purchases (disputed_at) WHERE disputed_at IS NOT NULL AND dispute_lost_at IS NULL;

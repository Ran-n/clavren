-- Trials: how many minutes of running time each product may be used without a key (NULL: none,
-- as every product made until now), and what each computer has used.
ALTER TABLE products ADD COLUMN trial_minutes INTEGER NULL CHECK (trial_minutes BETWEEN 1 AND 60000);

-- One row per product and computer. The computer is known only by a hash its application makes for
-- this product, so rows of different products can't be matched. `installation_hash` is BLAKE3 of
-- the random bytes the installation that started the trial keeps: only its count is believed.
-- `granted_seconds` is the time it was given, all of which counts as used for anyone else.
-- Everything depends on the whole key and on nothing else (BCNF); what is left isn't stored,
-- because the product's trial length can change. Rows are kept until the product is deleted:
-- deleting one would give that computer a new trial.
CREATE TABLE trials (
    product_id        UUID        NOT NULL REFERENCES products (id) ON DELETE CASCADE,
    computer_hash     BYTEA       NOT NULL CHECK (octet_length(computer_hash) = 32),
    installation_hash BYTEA       NOT NULL CHECK (octet_length(installation_hash) = 32),
    used_seconds      BIGINT      NOT NULL CHECK (used_seconds >= 0),
    granted_seconds   BIGINT      NOT NULL CHECK (granted_seconds >= used_seconds),
    started_at        TIMESTAMPTZ NOT NULL,
    last_asked_at     TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (product_id, computer_hash)
);

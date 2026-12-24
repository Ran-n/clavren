-- Purchases: keys sold online through a payment provider. The provider sells and takes the
-- money; Clavren records the purchase and issues its keys once the provider says it is paid.
--
-- A purchase keeps the price per key the buyer agreed to (`unit_amount`, `currency`): a fact of
-- the sale, not a copy of the product's price, which may change later, so the table stays BCNF.
-- The buyer's name and email are not stored here: they live on the customer the keys are issued
-- to, so deleting that customer still erases them. Payment records outlive products, licences
-- and customers: those links become NULL. Only the BLAKE3 hash of the buyer's secret is kept.
--
-- Refunds and disputes are reported by the provider, never made here. `refunded_amount` is the
-- total refunded so far (a full refund equals quantity × unit_amount, which is derived, not
-- stored) and `refunded_at` when it last grew. `disputed_at` is an open or lost dispute (a won one
-- clears it); `dispute_lost_at` when the seller lost it.
ALTER TABLE products
    ADD COLUMN sells_online BOOLEAN NOT NULL DEFAULT false,
    ADD CONSTRAINT products_sells_online_priced CHECK (NOT sells_online OR coalesce(price_amount, 0) > 0);

CREATE TABLE purchases (
    id UUID PRIMARY KEY,
    product_id UUID NULL REFERENCES products (id) ON DELETE SET NULL,
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 10),
    unit_amount BIGINT NOT NULL CHECK (unit_amount BETWEEN 1 AND 99999999),
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    method TEXT NOT NULL CHECK (method ~ '^[a-z_]{1,32}$'),
    provider TEXT NOT NULL CHECK (provider ~ '^[a-z_]{1,32}$'),
    checkout_ref TEXT NULL CHECK (length(checkout_ref) <= 255),
    payment_ref TEXT NULL CHECK (length(payment_ref) <= 255),
    secret_hash BYTEA NOT NULL UNIQUE,
    customer_id UUID NULL REFERENCES customers (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL,
    paid_at TIMESTAMPTZ NULL,
    ended_at TIMESTAMPTZ NULL,
    keys_collected_at TIMESTAMPTZ NULL,
    refunded_amount BIGINT NOT NULL DEFAULT 0,
    refunded_at TIMESTAMPTZ NULL,
    disputed_at TIMESTAMPTZ NULL,
    dispute_lost_at TIMESTAMPTZ NULL,
    UNIQUE (provider, payment_ref),
    CHECK (paid_at IS NULL OR payment_ref IS NOT NULL),
    CHECK (keys_collected_at IS NULL OR paid_at IS NOT NULL),
    CHECK (refunded_amount BETWEEN 0 AND quantity * unit_amount),
    CHECK ((refunded_amount = 0) = (refunded_at IS NULL)),
    CHECK (refunded_at IS NULL OR paid_at IS NOT NULL),
    CHECK (disputed_at IS NULL OR paid_at IS NOT NULL),
    CHECK (dispute_lost_at IS NULL OR disputed_at IS NOT NULL)
);

CREATE INDEX purchases_created_at ON purchases (created_at);
CREATE INDEX purchases_customer_id ON purchases (customer_id);

ALTER TABLE licenses ADD COLUMN purchase_id UUID NULL REFERENCES purchases (id) ON DELETE SET NULL;
CREATE INDEX licenses_purchase_id ON licenses (purchase_id);

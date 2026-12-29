-- How to get a key in Galician and in Spanish, for the product pages' visitors who read them.
-- `key_instructions` stays the default text (English), shown where a language has none of its own.
-- Each depends on the product's key only, so the table stays BCNF.
ALTER TABLE products
    ADD COLUMN key_instructions_gl TEXT NULL CHECK (char_length(key_instructions_gl) <= 2000),
    ADD COLUMN key_instructions_es TEXT NULL CHECK (char_length(key_instructions_es) <= 2000);

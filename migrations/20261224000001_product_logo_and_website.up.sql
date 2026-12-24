-- What the public pages show of a product besides its texts: its logo (an SVG, served from its own
-- address and shown only as an image) and its page on the website. Both depend on the product's
-- key only, so the table stays BCNF. The website's address becomes a link on a public page, so
-- nothing but https:// gets in.
ALTER TABLE products
    ADD COLUMN logo_svg TEXT NULL CHECK (octet_length(logo_svg) BETWEEN 1 AND 65536),
    ADD COLUMN website_url TEXT NULL CHECK (website_url LIKE 'https://_%' AND char_length(website_url) <= 500);

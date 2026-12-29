-- Deleting a product clears it from its purchases, and deleting a customer deletes the applications
-- they sent: without these, both read the whole table.
CREATE INDEX purchases_product ON purchases (product_id, id);
CREATE INDEX license_applications_email ON license_applications (lower(email));

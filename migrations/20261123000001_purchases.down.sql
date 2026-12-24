DROP INDEX licenses_purchase_id;
ALTER TABLE licenses DROP COLUMN purchase_id;
DROP TABLE purchases;
ALTER TABLE products DROP CONSTRAINT products_sells_online_priced, DROP COLUMN sells_online;

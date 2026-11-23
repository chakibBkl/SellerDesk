-- 0004_sales_checkout.sql
-- Add historical purchase cost snapshots to sale items and enforce
-- immutability for posted sales, sale items, payments and allocations.

ALTER TABLE sale_items
    ADD COLUMN purchase_unit_cost INTEGER NOT NULL DEFAULT 0 CHECK(purchase_unit_cost >= 0);

CREATE INDEX idx_sale_items_product ON sale_items(product_id);

-- Posted financial records are immutable in V1.
CREATE TRIGGER sales_no_update
BEFORE UPDATE ON sales
BEGIN
    SELECT RAISE(ABORT, 'posted sales are immutable');
END;

CREATE TRIGGER sales_no_delete
BEFORE DELETE ON sales
BEGIN
    SELECT RAISE(ABORT, 'posted sales are immutable');
END;

CREATE TRIGGER sale_items_no_update
BEFORE UPDATE ON sale_items
BEGIN
    SELECT RAISE(ABORT, 'posted sale items are immutable');
END;

CREATE TRIGGER sale_items_no_delete
BEFORE DELETE ON sale_items
BEGIN
    SELECT RAISE(ABORT, 'posted sale items are immutable');
END;

CREATE TRIGGER payments_no_update
BEFORE UPDATE ON payments
BEGIN
    SELECT RAISE(ABORT, 'posted payments are immutable');
END;

CREATE TRIGGER payments_no_delete
BEFORE DELETE ON payments
BEGIN
    SELECT RAISE(ABORT, 'posted payments are immutable');
END;

CREATE TRIGGER payment_allocations_no_update
BEFORE UPDATE ON payment_allocations
BEGIN
    SELECT RAISE(ABORT, 'posted payment allocations are immutable');
END;

CREATE TRIGGER payment_allocations_no_delete
BEFORE DELETE ON payment_allocations
BEGIN
    SELECT RAISE(ABORT, 'posted payment allocations are immutable');
END;

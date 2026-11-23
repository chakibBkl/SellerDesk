-- 0003_product_inventory_completion.sql
-- Complete the product/inventory foundation without rebuilding existing tables.
-- Adds local photo paths, movement reasons, database-level non-negative guards,
-- and append-only protection for the stock ledger.

ALTER TABLE products ADD COLUMN image_path TEXT;

ALTER TABLE stock_movements ADD COLUMN reason TEXT NOT NULL DEFAULT '';

-- Products must never hold negative money or stock values.
CREATE TRIGGER products_prevent_negative_insert
BEFORE INSERT ON products
WHEN NEW.purchase_price < 0
  OR NEW.stock_quantity < 0
  OR NEW.min_stock_threshold < 0
BEGIN
    SELECT RAISE(ABORT, 'product prices and stock values cannot be negative');
END;

CREATE TRIGGER products_prevent_negative_update
BEFORE UPDATE OF purchase_price, stock_quantity, min_stock_threshold ON products
WHEN NEW.purchase_price < 0
  OR NEW.stock_quantity < 0
  OR NEW.min_stock_threshold < 0
BEGIN
    SELECT RAISE(ABORT, 'product prices and stock values cannot be negative');
END;

-- Every stock movement records a positive quantity; movement_type gives direction.
CREATE TRIGGER stock_movements_validate_quantity
BEFORE INSERT ON stock_movements
WHEN NEW.quantity_change <= 0
BEGIN
    SELECT RAISE(ABORT, 'stock movement quantity must be positive');
END;

-- Manual adjustments must always explain why the stock changed.
CREATE TRIGGER stock_movements_validate_reason
BEFORE INSERT ON stock_movements
WHEN NEW.movement_type IN ('manual_increase', 'manual_decrease')
 AND length(trim(NEW.reason)) = 0
BEGIN
    SELECT RAISE(ABORT, 'manual stock movements require a reason');
END;

-- A decrease (manual or sale) cannot take the cached balance below zero.
CREATE TRIGGER stock_movements_prevent_negative_stock
BEFORE INSERT ON stock_movements
WHEN NEW.movement_type IN ('manual_decrease', 'sale')
 AND (SELECT stock_quantity FROM products WHERE id = NEW.product_id) < NEW.quantity_change
BEGIN
    SELECT RAISE(ABORT, 'stock cannot become negative');
END;

-- The stock ledger is append-only. Historical movements are immutable.
CREATE TRIGGER stock_movements_no_update
BEFORE UPDATE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock movements are append-only');
END;

CREATE TRIGGER stock_movements_no_delete
BEFORE DELETE ON stock_movements
BEGIN
    SELECT RAISE(ABORT, 'stock movements are append-only');
END;

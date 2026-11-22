-- 0002_inventory_foundation.sql
-- Inventory foundation: add purchase_price, stock_quantity, min_stock_threshold to products
-- and create stock_movements append-only ledger table

-- Add new columns to products table
ALTER TABLE products ADD COLUMN purchase_price INTEGER NOT NULL DEFAULT 0;
ALTER TABLE products ADD COLUMN stock_quantity INTEGER NOT NULL DEFAULT 0;
ALTER TABLE products ADD COLUMN min_stock_threshold INTEGER NOT NULL DEFAULT 0;

-- Create stock_movements append-only ledger table
CREATE TABLE stock_movements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    movement_type TEXT NOT NULL CHECK(movement_type IN ('initial_stock','manual_increase','manual_decrease','sale')),
    quantity_change INTEGER NOT NULL,
    unit_cost INTEGER,
    reference_id INTEGER,
    reference_type TEXT,
    notes TEXT,
    created_at TEXT NOT NULL
);

-- Create index on product_id for fast ledger lookups
CREATE INDEX idx_stock_movements_product ON stock_movements(product_id);
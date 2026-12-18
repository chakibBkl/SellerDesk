-- Phase 3 product classifications and exact special-unit inventory snapshots.
-- Existing products retain their unit stock interpretation and unknown origin.

-- Temporarily replace the append-only guards only for this atomic schema backfill.
-- The migration runs in a write transaction, then recreates these guards below.
DROP TRIGGER IF EXISTS sale_items_no_update;
DROP TRIGGER IF EXISTS purchase_items_no_update;

ALTER TABLE products ADD COLUMN product_type TEXT NOT NULL DEFAULT 'standard'
  CHECK (product_type IN ('standard', 'tobacco', 'nuts'));
ALTER TABLE products ADD COLUMN origin TEXT
  CHECK (origin IS NULL OR origin IN ('local', 'imported'));
ALTER TABLE products ADD COLUMN stock_unit TEXT NOT NULL DEFAULT 'unit'
  CHECK (stock_unit IN ('unit', 'cigarette', 'gram'));
ALTER TABLE products ADD COLUMN packs_per_carton INTEGER
  CHECK (packs_per_carton IS NULL OR packs_per_carton > 0);
ALTER TABLE products ADD COLUMN cigarettes_per_pack INTEGER
  CHECK (cigarettes_per_pack IS NULL OR cigarettes_per_pack > 0);
ALTER TABLE products ADD COLUMN tobacco_pack_price INTEGER
  CHECK (tobacco_pack_price IS NULL OR tobacco_pack_price > 0);
ALTER TABLE products ADD COLUMN tobacco_cigarette_price INTEGER
  CHECK (tobacco_cigarette_price IS NULL OR tobacco_cigarette_price > 0);
ALTER TABLE products ADD COLUMN nuts_purchase_price_per_kg INTEGER
  CHECK (nuts_purchase_price_per_kg IS NULL OR nuts_purchase_price_per_kg >= 0);
ALTER TABLE products ADD COLUMN nuts_selling_price_per_kg INTEGER
  CHECK (nuts_selling_price_per_kg IS NULL OR nuts_selling_price_per_kg > 0);
ALTER TABLE products ADD COLUMN inventory_cost_milli_dzd INTEGER NOT NULL DEFAULT 0
  CHECK (inventory_cost_milli_dzd >= 0);

CREATE TABLE tobacco_bundles (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
  cigarette_quantity INTEGER NOT NULL CHECK (cigarette_quantity > 0),
  selling_price INTEGER NOT NULL CHECK (selling_price > 0),
  is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(product_id, cigarette_quantity)
);
CREATE INDEX idx_tobacco_bundles_product ON tobacco_bundles(product_id, is_active, cigarette_quantity);

ALTER TABLE sale_items ADD COLUMN product_type_snapshot TEXT NOT NULL DEFAULT 'standard'
  CHECK (product_type_snapshot IN ('standard', 'tobacco', 'nuts'));
ALTER TABLE sale_items ADD COLUMN origin_snapshot TEXT
  CHECK (origin_snapshot IS NULL OR origin_snapshot IN ('local', 'imported'));
ALTER TABLE sale_items ADD COLUMN sale_unit TEXT NOT NULL DEFAULT 'unit';
ALTER TABLE sale_items ADD COLUMN sale_unit_quantity INTEGER NOT NULL DEFAULT 1
  CHECK (sale_unit_quantity > 0);
ALTER TABLE sale_items ADD COLUMN base_quantity INTEGER NOT NULL DEFAULT 0
  CHECK (base_quantity >= 0);
ALTER TABLE sale_items ADD COLUMN conversion_factor INTEGER NOT NULL DEFAULT 1
  CHECK (conversion_factor > 0);
ALTER TABLE sale_items ADD COLUMN configured_unit_price INTEGER NOT NULL DEFAULT 0
  CHECK (configured_unit_price >= 0);
ALTER TABLE sale_items ADD COLUMN override_reason TEXT;
ALTER TABLE sale_items ADD COLUMN cost_milli_dzd INTEGER
  CHECK (cost_milli_dzd IS NULL OR cost_milli_dzd >= 0);
UPDATE sale_items SET base_quantity = quantity, configured_unit_price = unit_price;

ALTER TABLE purchase_items ADD COLUMN purchase_unit TEXT NOT NULL DEFAULT 'unit';
ALTER TABLE purchase_items ADD COLUMN base_quantity INTEGER NOT NULL DEFAULT 0
  CHECK (base_quantity >= 0);
ALTER TABLE purchase_items ADD COLUMN conversion_factor INTEGER NOT NULL DEFAULT 1
  CHECK (conversion_factor > 0);
ALTER TABLE purchase_items ADD COLUMN cost_milli_dzd INTEGER
  CHECK (cost_milli_dzd IS NULL OR cost_milli_dzd >= 0);
ALTER TABLE purchase_items ADD COLUMN rounding_adjustment_milli_dzd INTEGER;
UPDATE purchase_items SET base_quantity = quantity;

ALTER TABLE stock_movements ADD COLUMN inventory_cost_change_milli_dzd INTEGER;
CREATE INDEX idx_products_type_origin ON products(product_type, origin, is_active);
CREATE INDEX idx_sale_items_type_origin ON sale_items(product_type_snapshot, origin_snapshot, sale_id);

CREATE TRIGGER sale_items_no_update BEFORE UPDATE ON sale_items
BEGIN SELECT RAISE(ABORT, 'posted sale items are immutable'); END;
CREATE TRIGGER purchase_items_no_update BEFORE UPDATE ON purchase_items
BEGIN SELECT RAISE(ABORT, 'posted purchase items are immutable'); END;

-- Special-product stock movements are still append-only and use the existing
-- integer base quantity. Cost deltas are optional for old standard movements.

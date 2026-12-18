CREATE TABLE management_security (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  pin_salt BLOB NOT NULL CHECK (length(pin_salt) >= 16),
  pin_hash BLOB NOT NULL CHECK (length(pin_hash) = 32),
  pin_iterations INTEGER NOT NULL CHECK (pin_iterations >= 100000),
  failed_attempts INTEGER NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
  locked_until_epoch INTEGER
);

CREATE TABLE management_audit_log (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  authorization_method TEXT NOT NULL DEFAULT 'management_pin'
    CHECK (authorization_method = 'management_pin'),
  actor_description TEXT NOT NULL DEFAULT 'PIN-authorized operator'
    CHECK (actor_description = 'PIN-authorized operator'),
  action_type TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id INTEGER,
  occurred_at TEXT NOT NULL,
  before_values_json TEXT CHECK (before_values_json IS NULL OR json_valid(before_values_json)),
  after_values_json TEXT CHECK (after_values_json IS NULL OR json_valid(after_values_json)),
  reason TEXT
);
CREATE INDEX idx_management_audit_entity ON management_audit_log(entity_type, entity_id, occurred_at, id);
CREATE INDEX idx_management_audit_date ON management_audit_log(occurred_at, id);
CREATE TRIGGER management_audit_no_update BEFORE UPDATE ON management_audit_log
BEGIN SELECT RAISE(ABORT, 'management audit log is immutable'); END;
CREATE TRIGGER management_audit_no_delete BEFORE DELETE ON management_audit_log
BEGIN SELECT RAISE(ABORT, 'management audit log is immutable'); END;

-- The singleton wallet row is created only when an operator configures the opening balance.
CREATE TABLE flexy_wallet (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  opening_balance_dzd INTEGER NOT NULL CHECK (opening_balance_dzd >= 0),
  opening_balance_set_at TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE flexy_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  default_margin_mode TEXT NOT NULL DEFAULT 'fixed'
    CHECK (default_margin_mode IN ('fixed', 'percentage')),
  fixed_margin_dzd INTEGER NOT NULL DEFAULT 20 CHECK (fixed_margin_dzd >= 0),
  percentage_margin_basis_points INTEGER NOT NULL DEFAULT 0
    CHECK (percentage_margin_basis_points >= 0),
  updated_at TEXT NOT NULL
);
INSERT INTO flexy_settings (id, updated_at)
VALUES (1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));

CREATE TABLE flexy_replenishments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  amount_dzd INTEGER NOT NULL CHECK (amount_dzd > 0),
  payment_date TEXT NOT NULL,
  notes TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX idx_flexy_replenishments_date ON flexy_replenishments(payment_date, id);

CREATE TABLE flexy_recharges (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  customer_id INTEGER REFERENCES customers(id) ON DELETE RESTRICT,
  face_value_dzd INTEGER NOT NULL CHECK (face_value_dzd > 0),
  margin_mode TEXT NOT NULL CHECK (margin_mode IN ('fixed', 'percentage')),
  margin_configured_value INTEGER NOT NULL CHECK (margin_configured_value >= 0),
  margin_dzd INTEGER NOT NULL CHECK (margin_dzd >= 0),
  cash_collected_dzd INTEGER NOT NULL CHECK (cash_collected_dzd = face_value_dzd + margin_dzd),
  created_at TEXT NOT NULL,
  notes TEXT
);
CREATE INDEX idx_flexy_recharges_date ON flexy_recharges(created_at, id);
CREATE INDEX idx_flexy_recharges_customer ON flexy_recharges(customer_id, created_at, id);

CREATE TABLE flexy_recharge_reversals (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  recharge_id INTEGER NOT NULL UNIQUE REFERENCES flexy_recharges(id) ON DELETE RESTRICT,
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  restored_credit_dzd INTEGER NOT NULL CHECK (restored_credit_dzd > 0),
  cash_refunded_dzd INTEGER NOT NULL CHECK (cash_refunded_dzd >= 0),
  reversed_margin_dzd INTEGER NOT NULL CHECK (reversed_margin_dzd >= 0),
  created_at TEXT NOT NULL
);
CREATE INDEX idx_flexy_reversals_recharge ON flexy_recharge_reversals(recharge_id);
CREATE TRIGGER flexy_replenishments_no_update BEFORE UPDATE ON flexy_replenishments
BEGIN SELECT RAISE(ABORT, 'Flexy replenishments are immutable'); END;
CREATE TRIGGER flexy_replenishments_no_delete BEFORE DELETE ON flexy_replenishments
BEGIN SELECT RAISE(ABORT, 'Flexy replenishments are immutable'); END;
CREATE TRIGGER flexy_recharges_no_update BEFORE UPDATE ON flexy_recharges
BEGIN SELECT RAISE(ABORT, 'Flexy recharges are immutable'); END;
CREATE TRIGGER flexy_recharges_no_delete BEFORE DELETE ON flexy_recharges
BEGIN SELECT RAISE(ABORT, 'Flexy recharges are immutable'); END;
CREATE TRIGGER flexy_reversals_no_update BEFORE UPDATE ON flexy_recharge_reversals
BEGIN SELECT RAISE(ABORT, 'Flexy reversals are immutable'); END;
CREATE TRIGGER flexy_reversals_no_delete BEFORE DELETE ON flexy_recharge_reversals
BEGIN SELECT RAISE(ABORT, 'Flexy reversals are immutable'); END;

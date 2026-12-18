-- Supplier accounts and purchase ledger. Existing customer/sales ledgers are untouched.

CREATE TABLE suppliers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
    phone TEXT,
    address TEXT,
    notes TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT
);

CREATE TABLE purchases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    purchase_number TEXT NOT NULL UNIQUE,
    supplier_id INTEGER NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    total_amount INTEGER NOT NULL CHECK(total_amount >= 0),
    notes TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE purchase_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    purchase_id INTEGER NOT NULL REFERENCES purchases(id) ON DELETE RESTRICT,
    product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    product_name TEXT NOT NULL,
    unit_purchase_price INTEGER NOT NULL CHECK(unit_purchase_price >= 0),
    quantity INTEGER NOT NULL CHECK(quantity > 0),
    subtotal INTEGER NOT NULL CHECK(subtotal >= 0)
);

CREATE TABLE supplier_payments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    supplier_id INTEGER NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount > 0),
    payment_method TEXT NOT NULL CHECK(payment_method IN ('cash', 'bank_transfer', 'other')),
    payment_date TEXT NOT NULL,
    notes TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE purchase_payment_allocations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    supplier_payment_id INTEGER NOT NULL REFERENCES supplier_payments(id) ON DELETE RESTRICT,
    purchase_id INTEGER NOT NULL REFERENCES purchases(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount > 0)
);

CREATE TABLE purchase_cancellations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    purchase_id INTEGER NOT NULL UNIQUE REFERENCES purchases(id) ON DELETE RESTRICT,
    purchase_number TEXT NOT NULL,
    reason TEXT NOT NULL CHECK(length(trim(reason)) > 0),
    cancelled_at TEXT NOT NULL,
    paid_amount INTEGER NOT NULL CHECK(paid_amount >= 0),
    cancelled_debt INTEGER NOT NULL CHECK(cancelled_debt >= 0)
);

CREATE TABLE purchase_payment_allocation_reversals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cancellation_id INTEGER NOT NULL REFERENCES purchase_cancellations(id) ON DELETE RESTRICT,
    allocation_id INTEGER NOT NULL UNIQUE REFERENCES purchase_payment_allocations(id) ON DELETE RESTRICT,
    amount INTEGER NOT NULL CHECK(amount > 0),
    created_at TEXT NOT NULL
);

CREATE INDEX idx_suppliers_name ON suppliers(name COLLATE NOCASE, id);
CREATE INDEX idx_purchases_supplier_created ON purchases(supplier_id, created_at, id);
CREATE INDEX idx_purchases_created ON purchases(created_at, id);
CREATE INDEX idx_purchase_items_purchase ON purchase_items(purchase_id, id);
CREATE INDEX idx_purchase_items_product ON purchase_items(product_id, purchase_id);
CREATE INDEX idx_supplier_payments_supplier_date ON supplier_payments(supplier_id, payment_date, id);
CREATE INDEX idx_supplier_payments_date ON supplier_payments(payment_date, id);
CREATE INDEX idx_purchase_allocations_payment ON purchase_payment_allocations(supplier_payment_id);
CREATE INDEX idx_purchase_allocations_purchase ON purchase_payment_allocations(purchase_id);
CREATE INDEX idx_purchase_cancellations_purchase ON purchase_cancellations(purchase_id);
CREATE INDEX idx_purchase_allocation_reversals_allocation ON purchase_payment_allocation_reversals(allocation_id);

CREATE TRIGGER purchases_no_update BEFORE UPDATE ON purchases
BEGIN SELECT RAISE(ABORT, 'posted purchases are immutable'); END;
CREATE TRIGGER purchases_no_delete BEFORE DELETE ON purchases
BEGIN SELECT RAISE(ABORT, 'posted purchases are immutable'); END;
CREATE TRIGGER purchase_items_no_update BEFORE UPDATE ON purchase_items
BEGIN SELECT RAISE(ABORT, 'posted purchase items are immutable'); END;
CREATE TRIGGER purchase_items_no_delete BEFORE DELETE ON purchase_items
BEGIN SELECT RAISE(ABORT, 'posted purchase items are immutable'); END;
CREATE TRIGGER supplier_payments_no_update BEFORE UPDATE ON supplier_payments
BEGIN SELECT RAISE(ABORT, 'posted supplier payments are immutable'); END;
CREATE TRIGGER supplier_payments_no_delete BEFORE DELETE ON supplier_payments
BEGIN SELECT RAISE(ABORT, 'posted supplier payments are immutable'); END;
CREATE TRIGGER purchase_allocations_no_update BEFORE UPDATE ON purchase_payment_allocations
BEGIN SELECT RAISE(ABORT, 'posted purchase payment allocations are immutable'); END;
CREATE TRIGGER purchase_allocations_no_delete BEFORE DELETE ON purchase_payment_allocations
BEGIN SELECT RAISE(ABORT, 'posted purchase payment allocations are immutable'); END;
CREATE TRIGGER purchase_cancellations_no_update BEFORE UPDATE ON purchase_cancellations
BEGIN SELECT RAISE(ABORT, 'purchase cancellations are immutable'); END;
CREATE TRIGGER purchase_cancellations_no_delete BEFORE DELETE ON purchase_cancellations
BEGIN SELECT RAISE(ABORT, 'purchase cancellations are immutable'); END;
CREATE TRIGGER purchase_allocation_reversals_no_update BEFORE UPDATE ON purchase_payment_allocation_reversals
BEGIN SELECT RAISE(ABORT, 'purchase payment allocation reversals are immutable'); END;
CREATE TRIGGER purchase_allocation_reversals_no_delete BEFORE DELETE ON purchase_payment_allocation_reversals
BEGIN SELECT RAISE(ABORT, 'purchase payment allocation reversals are immutable'); END;

CREATE TRIGGER purchase_allocations_validate_owner
BEFORE INSERT ON purchase_payment_allocations
WHEN NOT EXISTS (
    SELECT 1
    FROM supplier_payments sp
    JOIN purchases p ON p.id = NEW.purchase_id
    WHERE sp.id = NEW.supplier_payment_id
      AND sp.supplier_id = p.supplier_id
      AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)
)
BEGIN SELECT RAISE(ABORT, 'supplier payment and purchase must have the same supplier and be active'); END;

CREATE TRIGGER purchase_allocations_validate_payment_total
BEFORE INSERT ON purchase_payment_allocations
WHEN NEW.amount > COALESCE((
    SELECT sp.amount - COALESCE(SUM(a.amount - COALESCE((
        SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id
    ), 0)), 0)
    FROM supplier_payments sp
    LEFT JOIN purchase_payment_allocations a ON a.supplier_payment_id = sp.id
    WHERE sp.id = NEW.supplier_payment_id
    GROUP BY sp.id, sp.amount
), 0)
BEGIN SELECT RAISE(ABORT, 'purchase payment allocations exceed payment amount'); END;

CREATE TRIGGER purchase_allocations_validate_purchase_balance
BEFORE INSERT ON purchase_payment_allocations
WHEN NEW.amount > COALESCE((
    SELECT p.total_amount - COALESCE(SUM(a.amount - COALESCE((
        SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id
    ), 0)), 0)
    FROM purchases p
    LEFT JOIN purchase_payment_allocations a ON a.purchase_id = p.id
    WHERE p.id = NEW.purchase_id
    GROUP BY p.id, p.total_amount
), 0)
BEGIN SELECT RAISE(ABORT, 'purchase allocations exceed remaining purchase balance'); END;

CREATE TRIGGER purchase_allocation_reversals_validate
BEFORE INSERT ON purchase_payment_allocation_reversals
WHEN NOT EXISTS (
    SELECT 1
    FROM purchase_cancellations pc
    JOIN purchase_payment_allocations a ON a.id = NEW.allocation_id
    WHERE pc.id = NEW.cancellation_id
      AND pc.purchase_id = a.purchase_id
      AND NEW.amount = a.amount
)
BEGIN SELECT RAISE(ABORT, 'purchase allocation reversal does not match its cancelled purchase'); END;

CREATE TRIGGER purchase_stock_movement_reference_validate
BEFORE INSERT ON stock_movements
WHEN (NEW.reference_type = 'purchase' AND (
        NEW.movement_type != 'manual_increase'
        OR NOT EXISTS (
            SELECT 1 FROM purchase_items pi
            WHERE pi.purchase_id = NEW.reference_id AND pi.product_id = NEW.product_id
        )
    )) OR (NEW.reference_type = 'purchase_cancellation' AND (
        NEW.movement_type != 'manual_decrease'
        OR NOT EXISTS (
            SELECT 1 FROM purchase_cancellations pc
            JOIN purchase_items pi ON pi.purchase_id = pc.purchase_id
            WHERE pc.id = NEW.reference_id AND pi.product_id = NEW.product_id
        )
    ))
BEGIN SELECT RAISE(ABORT, 'stock movement does not match its purchase reference'); END;

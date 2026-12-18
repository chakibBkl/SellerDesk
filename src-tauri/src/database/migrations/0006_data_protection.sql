-- Additive records for auditable sale cancellation and cash refunds.
CREATE TABLE sale_cancellations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id INTEGER NOT NULL UNIQUE REFERENCES sales(id),
    sale_number TEXT NOT NULL,
    reason TEXT NOT NULL CHECK(length(trim(reason)) > 0),
    cancelled_at TEXT NOT NULL,
    responsible_user TEXT,
    refunded_amount INTEGER NOT NULL CHECK(refunded_amount >= 0),
    cancelled_debt INTEGER NOT NULL CHECK(cancelled_debt >= 0)
);

CREATE TABLE payment_allocation_reversals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cancellation_id INTEGER NOT NULL REFERENCES sale_cancellations(id),
    allocation_id INTEGER NOT NULL REFERENCES payment_allocations(id),
    amount INTEGER NOT NULL CHECK(amount > 0),
    created_at TEXT NOT NULL,
    UNIQUE(allocation_id)
);

CREATE TABLE cash_refunds (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cancellation_id INTEGER NOT NULL UNIQUE REFERENCES sale_cancellations(id),
    customer_id INTEGER REFERENCES customers(id),
    amount INTEGER NOT NULL CHECK(amount >= 0),
    refund_method TEXT NOT NULL CHECK(refund_method = 'cash'),
    created_at TEXT NOT NULL
);

CREATE INDEX idx_cancellations_sale ON sale_cancellations(sale_id);
CREATE INDEX idx_refunds_customer ON cash_refunds(customer_id, created_at);

CREATE TRIGGER sale_cancellations_no_update BEFORE UPDATE ON sale_cancellations
BEGIN SELECT RAISE(ABORT, 'sale cancellations are immutable'); END;
CREATE TRIGGER sale_cancellations_no_delete BEFORE DELETE ON sale_cancellations
BEGIN SELECT RAISE(ABORT, 'sale cancellations are immutable'); END;
CREATE TRIGGER allocation_reversals_no_update BEFORE UPDATE ON payment_allocation_reversals
BEGIN SELECT RAISE(ABORT, 'allocation reversals are immutable'); END;
CREATE TRIGGER allocation_reversals_no_delete BEFORE DELETE ON payment_allocation_reversals
BEGIN SELECT RAISE(ABORT, 'allocation reversals are immutable'); END;
CREATE TRIGGER cash_refunds_no_update BEFORE UPDATE ON cash_refunds
BEGIN SELECT RAISE(ABORT, 'cash refunds are immutable'); END;
CREATE TRIGGER cash_refunds_no_delete BEFORE DELETE ON cash_refunds
BEGIN SELECT RAISE(ABORT, 'cash refunds are immutable'); END;

CREATE TRIGGER allocation_reversals_validate
BEFORE INSERT ON payment_allocation_reversals
WHEN NOT EXISTS (
    SELECT 1 FROM payment_allocations pa
    JOIN sale_cancellations sc ON sc.sale_id = pa.sale_id
    WHERE pa.id = NEW.allocation_id
      AND sc.id = NEW.cancellation_id
      AND NEW.amount <= pa.amount
)
BEGIN SELECT RAISE(ABORT, 'allocation reversal does not match its cancelled sale'); END;

CREATE TRIGGER cash_refunds_validate
BEFORE INSERT ON cash_refunds
WHEN NOT EXISTS (
    SELECT 1 FROM sale_cancellations sc JOIN sales s ON s.id = sc.sale_id
    WHERE sc.id = NEW.cancellation_id
      AND sc.refunded_amount = NEW.amount
      AND s.customer_id IS NEW.customer_id
      AND NEW.refund_method = 'cash'
)
BEGIN SELECT RAISE(ABORT, 'cash refund does not match its cancellation'); END;

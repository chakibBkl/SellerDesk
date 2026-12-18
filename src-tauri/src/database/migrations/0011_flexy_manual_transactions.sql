-- Independent manually recorded Flexy sales. Legacy wallet transactions remain untouched.
CREATE TABLE flexy_manual_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    amount_dzd INTEGER NOT NULL CHECK (amount_dzd >= 0),
    profit_dzd INTEGER NOT NULL CHECK (profit_dzd >= 0),
    total_collected_dzd INTEGER NOT NULL CHECK (total_collected_dzd = amount_dzd + profit_dzd),
    created_at TEXT NOT NULL
);

CREATE INDEX idx_flexy_manual_transactions_date
    ON flexy_manual_transactions(created_at, id);

CREATE TRIGGER flexy_manual_transactions_no_update
BEFORE UPDATE ON flexy_manual_transactions
BEGIN SELECT RAISE(ABORT, 'Flexy transactions are immutable'); END;

CREATE TRIGGER flexy_manual_transactions_no_delete
BEFORE DELETE ON flexy_manual_transactions
BEGIN SELECT RAISE(ABORT, 'Flexy transactions are immutable'); END;

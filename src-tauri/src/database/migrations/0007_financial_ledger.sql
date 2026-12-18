-- Additive financial ledger schema for customer account management.
-- This migration adds tables and columns needed for customer payment tracking,
-- allocation history, and financial summaries.

-- Ensure schema_migrations table exists and record this migration
-- (handled by the migration runner)

-- Create payment allocation reversal tracking table
CREATE TABLE IF NOT EXISTS payment_allocation_reversals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    allocation_id INTEGER NOT NULL REFERENCES payment_allocations(id),
    reason TEXT NOT NULL CHECK(length(trim(reason)) > 0),
    created_at TEXT NOT NULL,
    UNIQUE(allocation_id)
);

-- Create index for quick lookup of reversal records
CREATE INDEX IF NOT EXISTS idx_allocations_reversals ON payment_allocation_reversals(allocation_id, created_at);

-- Create customer credit tracking table
CREATE TABLE IF NOT EXISTS customer_credit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER NOT NULL UNIQUE REFERENCES customers(id),
    total_unallocated INTEGER NOT NULL DEFAULT 0 CHECK(total_unallocated >= 0),
    updated_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

-- Create index for customer credit lookups
CREATE INDEX IF NOT EXISTS idx_customer_credit_customer ON customer_credit(customer_id);



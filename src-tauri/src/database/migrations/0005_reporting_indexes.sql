-- Support local-date filtering and newest-first ordering in inventory reports.
CREATE INDEX idx_stock_movements_created
    ON stock_movements(created_at, id);

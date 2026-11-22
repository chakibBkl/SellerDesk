CREATE TABLE customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
    phone TEXT,
    address TEXT,
    notes TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT
);

CREATE TABLE products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
    description TEXT,
    price INTEGER NOT NULL CHECK(price > 0),
    is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE sales (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_number TEXT NOT NULL UNIQUE,
    customer_id INTEGER REFERENCES customers(id),
    total_amount INTEGER NOT NULL CHECK(total_amount > 0),
    notes TEXT,
    created_at TEXT NOT NULL,
    voided_at TEXT
);

CREATE TABLE sale_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sale_id INTEGER NOT NULL REFERENCES sales(id),
    product_id INTEGER REFERENCES products(id),
    product_name TEXT NOT NULL,
    unit_price INTEGER NOT NULL CHECK(unit_price > 0),
    quantity INTEGER NOT NULL CHECK(quantity > 0),
    subtotal INTEGER NOT NULL CHECK(subtotal >= 0)
);

CREATE TABLE payments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    customer_id INTEGER REFERENCES customers(id),
    amount INTEGER NOT NULL CHECK(amount > 0),
    payment_method TEXT NOT NULL
        CHECK(payment_method IN ('cash', 'bank_transfer', 'other')),
    payment_date TEXT NOT NULL,
    notes TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE payment_allocations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    payment_id INTEGER NOT NULL REFERENCES payments(id),
    sale_id INTEGER NOT NULL REFERENCES sales(id),
    amount INTEGER NOT NULL CHECK(amount > 0),
    UNIQUE(payment_id, sale_id)
);

CREATE INDEX idx_sales_customer_created
    ON sales(customer_id, created_at, id);

CREATE INDEX idx_sales_created
    ON sales(created_at, id);

CREATE INDEX idx_sale_items_sale
    ON sale_items(sale_id);

CREATE INDEX idx_payments_customer_date
    ON payments(customer_id, payment_date, id);

CREATE INDEX idx_payments_date
    ON payments(payment_date, id);

CREATE INDEX idx_allocations_payment
    ON payment_allocations(payment_id);

CREATE INDEX idx_allocations_sale
    ON payment_allocations(sale_id);

CREATE INDEX idx_products_active_name
    ON products(is_active, name);

CREATE INDEX idx_customers_name
    ON customers(name);

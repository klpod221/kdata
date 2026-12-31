-- KData Demo Schema & Seed Data for SQLite 3
-- Usage: sqlite3 docker/kdata_demo.db < docker/init/sqlite/seed.sql

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    full_name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL DEFAULT 'customer',
    is_active INTEGER NOT NULL DEFAULT 1,
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    category_id INTEGER NOT NULL REFERENCES categories(id),
    sku TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    price REAL NOT NULL,
    stock INTEGER NOT NULL DEFAULT 0,
    specs TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending',
    total_amount REAL NOT NULL DEFAULT 0,
    notes TEXT,
    placed_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS order_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    product_id INTEGER NOT NULL REFERENCES products(id),
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price REAL NOT NULL
);

CREATE VIEW IF NOT EXISTS v_order_summary AS
SELECT
    o.id AS order_id,
    u.full_name,
    u.email,
    o.status,
    o.total_amount,
    COUNT(oi.id) AS item_count,
    o.placed_at
FROM orders o
JOIN users u ON u.id = o.user_id
LEFT JOIN order_items oi ON oi.order_id = o.id
GROUP BY o.id, u.full_name, u.email, o.status, o.total_amount, o.placed_at;

INSERT OR IGNORE INTO users (full_name, email, role, is_active, metadata) VALUES
    ('Bùi Thanh Xuân', 'klpod221@gmail.com', 'admin', 1, '{"theme":"dark","plan":"pro"}'),
    ('Nguyễn Minh Anh', 'minhanh@example.com', 'customer', 1, '{"theme":"light","city":"Hanoi"}'),
    ('Trần Quốc Bảo', 'quocbao@example.com', 'customer', 1, '{"theme":"dark","city":"HCMC"}'),
    ('Lê Thu Hà', 'thuha@example.com', 'staff', 1, '{"department":"support"}');

INSERT OR IGNORE INTO categories (slug, name) VALUES
    ('laptops', 'Laptops'),
    ('keyboards', 'Mechanical Keyboards'),
    ('monitors', 'Monitors');

INSERT OR IGNORE INTO products (category_id, sku, name, price, stock, specs) VALUES
    (1, 'LAP-001', 'ThinkPad X1 Carbon Gen 12', 1799.00, 12, '{"cpu":"Core Ultra 7","ram_gb":32}'),
    (2, 'KEY-001', 'HHKB Professional Hybrid', 319.00, 25, '{"switch":"Topre 45g","layout":"60%"}'),
    (3, 'MON-001', 'Dell UltraSharp U2724DE', 549.00, 15, '{"size":"27in","hz":120}');

INSERT INTO orders (user_id, status, total_amount, notes) VALUES
    (1, 'completed', 2118.00, 'Express delivery'),
    (2, 'processing', 549.00, NULL),
    (3, 'pending', 319.00, 'Gift wrap');

INSERT INTO order_items (order_id, product_id, quantity, unit_price) VALUES
    (1, 1, 1, 1799.00),
    (1, 2, 1, 319.00),
    (2, 3, 1, 549.00),
    (3, 2, 1, 319.00);

-- KData Demo Schema & Seed Data for PostgreSQL 16

CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
    id BIGSERIAL PRIMARY KEY,
    external_id UUID NOT NULL DEFAULT gen_random_uuid(),
    full_name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL DEFAULT 'customer',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    avatar_bytes BYTEA,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS categories (
    id BIGSERIAL PRIMARY KEY,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS products (
    id BIGSERIAL PRIMARY KEY,
    category_id BIGINT NOT NULL REFERENCES categories(id) ON DELETE RESTRICT,
    sku TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    price NUMERIC(12, 2) NOT NULL,
    stock INT NOT NULL DEFAULT 0,
    specs JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS orders (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'pending',
    total_amount NUMERIC(12, 2) NOT NULL DEFAULT 0,
    notes TEXT,
    placed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS order_items (
    id BIGSERIAL PRIMARY KEY,
    order_id BIGINT NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    product_id BIGINT NOT NULL REFERENCES products(id) ON DELETE RESTRICT,
    quantity INT NOT NULL CHECK (quantity > 0),
    unit_price NUMERIC(12, 2) NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_products_category_id ON products(category_id);
CREATE INDEX IF NOT EXISTS idx_orders_user_id ON orders(user_id);
CREATE INDEX IF NOT EXISTS idx_orders_status ON orders(status);
CREATE INDEX IF NOT EXISTS idx_order_items_order_id ON order_items(order_id);

CREATE OR REPLACE VIEW v_order_summary AS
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

INSERT INTO users (full_name, email, role, is_active, metadata, avatar_bytes) VALUES
    ('Bùi Thanh Xuân', 'klpod221@gmail.com', 'admin', TRUE, '{"theme":"dark","plan":"pro","tags":["founder","rust"]}', decode('89504e470d0a1a0a', 'hex')),
    ('Nguyễn Minh Anh', 'minhanh@example.com', 'customer', TRUE, '{"theme":"light","city":"Hanoi"}', NULL),
    ('Trần Quốc Bảo', 'quocbao@example.com', 'customer', TRUE, '{"theme":"dark","city":"HCMC","newsletter":true}', NULL),
    ('Lê Thu Hà', 'thuha@example.com', 'staff', TRUE, '{"department":"support","shift":"morning"}', NULL),
    ('Phạm Gia Huy', 'giahuy@example.com', 'customer', FALSE, '{"reason":"inactive_90d"}', NULL)
ON CONFLICT (email) DO NOTHING;

INSERT INTO categories (slug, name) VALUES
    ('laptops', 'Laptops'),
    ('keyboards', 'Mechanical Keyboards'),
    ('monitors', 'Monitors'),
    ('accessories', 'Accessories')
ON CONFLICT (slug) DO NOTHING;

INSERT INTO products (category_id, sku, name, price, stock, specs) VALUES
    (1, 'LAP-001', 'ThinkPad X1 Carbon Gen 12', 1799.00, 12, '{"cpu":"Core Ultra 7","ram_gb":32,"storage":"1TB NVMe"}'),
    (1, 'LAP-002', 'Framework Laptop 13 AMD', 1399.00, 8, '{"cpu":"Ryzen 7 7840U","ram_gb":32,"modular":true}'),
    (2, 'KEY-001', 'HHKB Professional Hybrid', 319.00, 25, '{"switch":"Topre 45g","layout":"60%"}'),
    (2, 'KEY-002', 'Keychron Q1 Pro', 199.00, 34, '{"switch":"Banana","wireless":true}'),
    (3, 'MON-001', 'Dell UltraSharp U2724DE', 549.00, 15, '{"size":"27in","hz":120,"panel":"IPS Black"}'),
    (4, 'ACC-001', 'CalDigit TS4 Thunderbolt Dock', 379.00, 20, '{"ports":18,"power_w":98}')
ON CONFLICT (sku) DO NOTHING;

INSERT INTO orders (user_id, status, total_amount, notes) VALUES
    (1, 'completed', 2118.00, 'Express delivery requested'),
    (2, 'processing', 549.00, NULL),
    (3, 'completed', 578.00, 'Gift wrap'),
    (4, 'pending', 1399.00, 'Office equipment request');

INSERT INTO order_items (order_id, product_id, quantity, unit_price) VALUES
    (1, 1, 1, 1799.00),
    (1, 3, 1, 319.00),
    (2, 5, 1, 549.00),
    (3, 4, 1, 199.00),
    (3, 6, 1, 379.00),
    (4, 2, 1, 1399.00);

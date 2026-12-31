-- KData Demo Schema & Seed Data for MySQL 8.4

CREATE TABLE IF NOT EXISTS users (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    full_name VARCHAR(120) NOT NULL,
    email VARCHAR(190) NOT NULL UNIQUE,
    role VARCHAR(32) NOT NULL DEFAULT 'customer',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    metadata JSON NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
) ENGINE=InnoDB;

CREATE TABLE IF NOT EXISTS categories (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    slug VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(120) NOT NULL
) ENGINE=InnoDB;

CREATE TABLE IF NOT EXISTS products (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    category_id BIGINT NOT NULL,
    sku VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(160) NOT NULL,
    price DECIMAL(12, 2) NOT NULL,
    stock INT NOT NULL DEFAULT 0,
    specs JSON NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT fk_products_category FOREIGN KEY (category_id) REFERENCES categories(id)
) ENGINE=InnoDB;

CREATE TABLE IF NOT EXISTS orders (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    user_id BIGINT NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'pending',
    total_amount DECIMAL(12, 2) NOT NULL DEFAULT 0,
    notes TEXT NULL,
    placed_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT fk_orders_user FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
) ENGINE=InnoDB;

CREATE TABLE IF NOT EXISTS order_items (
    id BIGINT AUTO_INCREMENT PRIMARY KEY,
    order_id BIGINT NOT NULL,
    product_id BIGINT NOT NULL,
    quantity INT NOT NULL,
    unit_price DECIMAL(12, 2) NOT NULL,
    CONSTRAINT fk_order_items_order FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE,
    CONSTRAINT fk_order_items_product FOREIGN KEY (product_id) REFERENCES products(id)
) ENGINE=InnoDB;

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

INSERT IGNORE INTO users (full_name, email, role, is_active, metadata) VALUES
    ('Bùi Thanh Xuân', 'klpod221@gmail.com', 'admin', TRUE, JSON_OBJECT('theme', 'dark', 'plan', 'pro')),
    ('Nguyễn Minh Anh', 'minhanh@example.com', 'customer', TRUE, JSON_OBJECT('theme', 'light', 'city', 'Hanoi')),
    ('Trần Quốc Bảo', 'quocbao@example.com', 'customer', TRUE, JSON_OBJECT('theme', 'dark', 'city', 'HCMC')),
    ('Lê Thu Hà', 'thuha@example.com', 'staff', TRUE, JSON_OBJECT('department', 'support'));

INSERT IGNORE INTO categories (slug, name) VALUES
    ('laptops', 'Laptops'),
    ('keyboards', 'Mechanical Keyboards'),
    ('monitors', 'Monitors');

INSERT IGNORE INTO products (category_id, sku, name, price, stock, specs) VALUES
    (1, 'LAP-001', 'ThinkPad X1 Carbon Gen 12', 1799.00, 12, JSON_OBJECT('cpu', 'Core Ultra 7', 'ram_gb', 32)),
    (2, 'KEY-001', 'HHKB Professional Hybrid', 319.00, 25, JSON_OBJECT('switch', 'Topre 45g', 'layout', '60%')),
    (3, 'MON-001', 'Dell UltraSharp U2724DE', 549.00, 15, JSON_OBJECT('size', '27in', 'hz', 120));

INSERT INTO orders (user_id, status, total_amount, notes) VALUES
    (1, 'completed', 2118.00, 'Express delivery'),
    (2, 'processing', 549.00, NULL),
    (3, 'pending', 319.00, 'Check stock before shipping');

INSERT INTO order_items (order_id, product_id, quantity, unit_price) VALUES
    (1, 1, 1, 1799.00),
    (1, 2, 1, 319.00),
    (2, 3, 1, 549.00),
    (3, 2, 1, 319.00);

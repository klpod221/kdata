-- KData Demo Schema & Seed Data for Microsoft SQL Server 2022

IF DB_ID('kdata_demo') IS NULL
BEGIN
    CREATE DATABASE kdata_demo;
END
GO

USE kdata_demo;
GO

IF OBJECT_ID('dbo.orders', 'U') IS NULL
BEGIN
    IF OBJECT_ID('dbo.users', 'U') IS NULL
    BEGIN
        CREATE TABLE dbo.users (
            id INT IDENTITY(1,1) PRIMARY KEY,
            full_name NVARCHAR(120) NOT NULL,
            email NVARCHAR(190) NOT NULL UNIQUE,
            role NVARCHAR(32) NOT NULL DEFAULT 'customer',
            is_active BIT NOT NULL DEFAULT 1,
            created_at DATETIME2 NOT NULL DEFAULT SYSUTCDATETIME()
        );
    END

    IF OBJECT_ID('dbo.products', 'U') IS NULL
    BEGIN
        CREATE TABLE dbo.products (
            id INT IDENTITY(1,1) PRIMARY KEY,
            sku NVARCHAR(64) NOT NULL UNIQUE,
            name NVARCHAR(160) NOT NULL,
            price DECIMAL(12, 2) NOT NULL,
            stock INT NOT NULL DEFAULT 0
        );
    END

    CREATE TABLE dbo.orders (
        id INT IDENTITY(1,1) PRIMARY KEY,
        user_id INT NOT NULL REFERENCES dbo.users(id),
        product_id INT NOT NULL REFERENCES dbo.products(id),
        quantity INT NOT NULL DEFAULT 1,
        status NVARCHAR(32) NOT NULL DEFAULT 'pending',
        total_amount DECIMAL(12, 2) NOT NULL,
        placed_at DATETIME2 NOT NULL DEFAULT SYSUTCDATETIME()
    );

    INSERT INTO dbo.users (full_name, email, role, is_active) VALUES
        (N'Bùi Thanh Xuân', N'klpod221@gmail.com', N'admin', 1),
        (N'Nguyễn Minh Anh', N'minhanh@example.com', N'customer', 1),
        (N'Trần Quốc Bảo', N'quocbao@example.com', N'customer', 1);

    INSERT INTO dbo.products (sku, name, price, stock) VALUES
        (N'LAP-001', N'ThinkPad X1 Carbon Gen 12', 1799.00, 12),
        (N'KEY-001', N'HHKB Professional Hybrid', 319.00, 25),
        (N'MON-001', N'Dell UltraSharp U2724DE', 549.00, 15);

    INSERT INTO dbo.orders (user_id, product_id, quantity, status, total_amount) VALUES
        (1, 1, 1, N'completed', 1799.00),
        (2, 2, 2, N'processing', 638.00),
        (3, 3, 1, N'pending', 549.00);
END
GO

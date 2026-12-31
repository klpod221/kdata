// KData Demo Seed Data for MongoDB 7

const dbDemo = db.getSiblingDB("kdata_demo");

dbDemo.users.createIndex({ email: 1 }, { unique: true });
dbDemo.products.createIndex({ sku: 1 }, { unique: true });
dbDemo.orders.createIndex({ userEmail: 1, status: 1 });

dbDemo.users.insertMany([
  {
    fullName: "Bùi Thanh Xuân",
    email: "klpod221@gmail.com",
    role: "admin",
    isActive: true,
    preferences: { theme: "dark", accent: "#8b5cf6", language: "vi" },
    tags: ["founder", "rust", "gpui"],
    createdAt: new Date(),
  },
  {
    fullName: "Nguyễn Minh Anh",
    email: "minhanh@example.com",
    role: "customer",
    isActive: true,
    preferences: { theme: "light", city: "Hanoi" },
    tags: ["beta"],
    createdAt: new Date(),
  },
  {
    fullName: "Trần Quốc Bảo",
    email: "quocbao@example.com",
    role: "customer",
    isActive: true,
    preferences: { theme: "dark", city: "HCMC" },
    tags: ["newsletter"],
    createdAt: new Date(),
  },
]);

dbDemo.products.insertMany([
  {
    sku: "LAP-001",
    name: "ThinkPad X1 Carbon Gen 12",
    category: "laptops",
    price: 1799.0,
    stock: 12,
    specs: { cpu: "Core Ultra 7", ramGb: 32, storage: "1TB NVMe" },
  },
  {
    sku: "KEY-001",
    name: "HHKB Professional Hybrid",
    category: "keyboards",
    price: 319.0,
    stock: 25,
    specs: { switch: "Topre 45g", layout: "60%" },
  },
  {
    sku: "MON-001",
    name: "Dell UltraSharp U2724DE",
    category: "monitors",
    price: 549.0,
    stock: 15,
    specs: { size: "27in", hz: 120, panel: "IPS Black" },
  },
]);

dbDemo.orders.insertMany([
  {
    userEmail: "klpod221@gmail.com",
    status: "completed",
    totalAmount: 2118.0,
    items: [
      { sku: "LAP-001", qty: 1, unitPrice: 1799.0 },
      { sku: "KEY-001", qty: 1, unitPrice: 319.0 },
    ],
    placedAt: new Date(),
  },
  {
    userEmail: "minhanh@example.com",
    status: "processing",
    totalAmount: 549.0,
    items: [{ sku: "MON-001", qty: 1, unitPrice: 549.0 }],
    placedAt: new Date(),
  },
]);

dbDemo.events.insertMany([
  { type: "app_open", user: "klpod221@gmail.com", app: "kdata", ts: new Date() },
  { type: "query_run", user: "klpod221@gmail.com", engine: "postgres", elapsedMs: 12, ts: new Date() },
  { type: "export_csv", user: "minhanh@example.com", rows: 250, ts: new Date() },
]);

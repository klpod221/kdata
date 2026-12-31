#!/bin/sh
set -eu

redis-cli -h redis <<'EOF'
SET app:config:theme "dark"
SET app:config:accent "#8b5cf6"
SET app:stats:visits 42081
SET session:demo "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9" EX 86400

HSET user:1:profile name "Bui Thanh Xuan" email "klpod221@gmail.com" role "admin"
HSET user:2:profile name "Nguyen Minh Anh" email "minhanh@example.com" role "customer"

DEL queue:jobs
RPUSH queue:jobs "sync:emails" "export:report:pdf" "cleanup:temp"

DEL tags:popular
SADD tags:popular "rust" "gpui" "postgres" "redis" "mongodb" "sqlite"

DEL leaderboard:scores
ZADD leaderboard:scores 1250 "klpod221" 980 "minhanh" 840 "quocbao" 720 "thuha"
EOF

echo "Redis seed complete."

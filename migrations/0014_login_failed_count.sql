-- The auth layer tracks consecutive failed logins to lock an account, but
-- the column was never added to the schema. Without it every login fails
-- inside mark_login_success.
ALTER TABLE users ADD COLUMN IF NOT EXISTS failed_login_count integer NOT NULL DEFAULT 0;

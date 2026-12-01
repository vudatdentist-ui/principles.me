CREATE TABLE IF NOT EXISTS principles_sso_code (
    code_hash text PRIMARY KEY,
    challenge text NOT NULL,
    user_id integer NOT NULL REFERENCES "user"(id) ON DELETE CASCADE,
    email text NOT NULL,
    expires_at timestamptz NOT NULL DEFAULT now() + interval '90 seconds'
);
CREATE INDEX IF NOT EXISTS principles_sso_code_expires_at ON principles_sso_code (expires_at);

ALTER TABLE users ADD COLUMN pmail_subject text;

CREATE UNIQUE INDEX users_pmail_subject_unique
  ON users (pmail_subject)
  WHERE pmail_subject IS NOT NULL;

ALTER TABLE journal_entries
  DROP CONSTRAINT journal_entries_body_check,
  ADD CONSTRAINT journal_entries_body_check CHECK (length(body) BETWEEN 1 AND 32000);

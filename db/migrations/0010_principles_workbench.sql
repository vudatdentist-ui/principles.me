CREATE TABLE library_imports (
  digest text PRIMARY KEY,
  locations text[],
  claim_id uuid,
  claim_until timestamptz,
  indexed_at timestamptz
);

CREATE TABLE journal_entries (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  kind text NOT NULL CHECK (kind IN ('note', 'error')),
  body text NOT NULL CHECK (length(body) BETWEEN 1 AND 8000),
  lesson text CHECK (length(lesson) <= 3000),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  UNIQUE (id, workspace_id)
);
CREATE INDEX journal_entries_recent ON journal_entries (workspace_id, created_at DESC, id);

ALTER TABLE principles ADD COLUMN origin_journal_entry_id uuid;
ALTER TABLE principles ADD CONSTRAINT principles_origin_journal_workspace_fk
  FOREIGN KEY (origin_journal_entry_id, workspace_id)
  REFERENCES journal_entries (id, workspace_id) ON DELETE SET NULL (origin_journal_entry_id);

CREATE TABLE principle_versions (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  principle_id uuid NOT NULL,
  previous_trigger text NOT NULL,
  previous_rule text NOT NULL,
  previous_rationale text,
  previous_state text NOT NULL,
  revised_trigger text NOT NULL,
  revised_rule text NOT NULL,
  revised_rationale text,
  revised_state text NOT NULL,
  reason text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  FOREIGN KEY (principle_id, workspace_id) REFERENCES principles (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX principle_versions_by_principle ON principle_versions (workspace_id, principle_id, created_at DESC);

CREATE TABLE decision_entries (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  principle_id uuid NOT NULL,
  principle_trigger text NOT NULL,
  principle_rule text NOT NULL,
  situation text NOT NULL,
  expected text NOT NULL,
  outcome text,
  adherence text CHECK (adherence IN ('followed', 'partly', 'departed')),
  created_at timestamptz NOT NULL DEFAULT now(),
  reviewed_at timestamptz,
  CHECK ((outcome IS NULL) = (reviewed_at IS NULL) AND (adherence IS NULL) = (reviewed_at IS NULL)),
  FOREIGN KEY (principle_id, workspace_id) REFERENCES principles (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX decision_entries_recent ON decision_entries (workspace_id, created_at DESC, id);

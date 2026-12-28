-- One cycle for people and organizations: situation, choice, outcome, lesson.
-- Additive only. The previous release keeps working on this schema.
CREATE TABLE decisions (
  id uuid PRIMARY KEY,
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  created_by_user_id uuid NOT NULL REFERENCES users(id),
  responsible_user_id uuid NOT NULL REFERENCES users(id),
  kind text NOT NULL DEFAULT 'decision' CHECK (kind IN ('problem', 'decision')),
  stage text NOT NULL DEFAULT 'open'
    CHECK (stage IN ('open', 'gathering', 'decided', 'reviewed', 'closed')),
  situation text NOT NULL CHECK (length(situation) BETWEEN 1 AND 32000),
  dialogue jsonb NOT NULL DEFAULT '[]'::jsonb,
  guidance jsonb,
  cause text CHECK (length(cause) BETWEEN 1 AND 4000),
  proposal text CHECK (length(proposal) BETWEEN 1 AND 4000),
  domain text CHECK (length(domain) BETWEEN 1 AND 60),
  choice text CHECK (length(choice) BETWEEN 1 AND 4000),
  expected text CHECK (length(expected) BETWEEN 1 AND 4000),
  -- True when the choice is the proposal that people gave views on.
  adopted boolean NOT NULL DEFAULT false,
  review_on date,
  remind boolean NOT NULL DEFAULT false,
  reminded_at timestamptz,
  outcome text CHECK (length(outcome) BETWEEN 1 AND 4000),
  result text CHECK (result IN ('better', 'expected', 'mixed', 'worse')),
  lesson text CHECK (length(lesson) BETWEEN 1 AND 4000),
  learning jsonb,
  revision integer NOT NULL DEFAULT 0,
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  decided_at timestamptz,
  reviewed_at timestamptz,
  UNIQUE (id, workspace_id),
  CHECK (stage NOT IN ('decided', 'reviewed') OR
    (choice IS NOT NULL AND expected IS NOT NULL AND review_on IS NOT NULL AND decided_at IS NOT NULL)),
  CHECK ((stage = 'reviewed') = (reviewed_at IS NOT NULL)),
  CHECK (stage <> 'reviewed' OR (outcome IS NOT NULL AND result IS NOT NULL))
);
CREATE INDEX decisions_recent ON decisions (workspace_id, created_at DESC, id DESC);
CREATE INDEX decisions_reminders ON decisions (review_on)
  WHERE stage = 'decided' AND remind AND reminded_at IS NULL;

-- Wording is copied so later revisions do not rewrite what a decision relied on.
CREATE TABLE decision_principles (
  workspace_id uuid NOT NULL,
  decision_id uuid NOT NULL,
  principle_id uuid NOT NULL,
  trigger text NOT NULL,
  rule text NOT NULL,
  PRIMARY KEY (decision_id, principle_id),
  FOREIGN KEY (decision_id, workspace_id) REFERENCES decisions (id, workspace_id) ON DELETE CASCADE,
  FOREIGN KEY (principle_id, workspace_id) REFERENCES principles (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX decision_principles_by_principle ON decision_principles (workspace_id, principle_id);

-- One final view per person, written before seeing the others.
CREATE TABLE decision_views (
  workspace_id uuid NOT NULL,
  decision_id uuid NOT NULL,
  user_id uuid NOT NULL REFERENCES users(id),
  stance text NOT NULL CHECK (stance IN ('support', 'against', 'unsure')),
  reasoning text NOT NULL CHECK (length(reasoning) BETWEEN 1 AND 4000),
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (decision_id, user_id),
  FOREIGN KEY (decision_id, workspace_id) REFERENCES decisions (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX decision_views_by_person ON decision_views (workspace_id, user_id);

CREATE TABLE organization_invitations (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES organization_profiles(workspace_id) ON DELETE CASCADE,
  email_normalized text NOT NULL,
  invited_by_user_id uuid NOT NULL REFERENCES users(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  expires_at timestamptz NOT NULL DEFAULT now() + interval '14 days',
  UNIQUE (workspace_id, email_normalized)
);
CREATE INDEX organization_invitations_by_email ON organization_invitations (email_normalized);

ALTER TABLE workspace_memberships
  DROP CONSTRAINT workspace_memberships_role_check,
  ADD CONSTRAINT workspace_memberships_role_check CHECK (role IN ('owner', 'admin', 'member'));

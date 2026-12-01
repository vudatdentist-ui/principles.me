ALTER TABLE practice_cases
  ADD COLUMN goal text CHECK (length(goal) BETWEEN 1 AND 500);

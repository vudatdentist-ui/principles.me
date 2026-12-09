ALTER TABLE practice_cases
  DROP CONSTRAINT practice_cases_situation_check,
  ADD CONSTRAINT practice_cases_situation_check CHECK (length(situation) BETWEEN 1 AND 32000);

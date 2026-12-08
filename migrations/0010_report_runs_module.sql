-- Report runs record ad-hoc exports too, so they need the module label.
ALTER TABLE report_runs ADD COLUMN IF NOT EXISTS module text;

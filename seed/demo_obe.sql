-- Demo OBE data: program outcomes, course outcomes, mappings and attainment.
-- Runs only when the institution has no program outcomes (guarded by seed.rs).

SELECT set_config('app.tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', false);

INSERT INTO obe_program_outcomes (id, institution_id, program_id, code, statement) VALUES
 ('cccccccc-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'PO1', 'Engineering knowledge: apply mathematics, science and engineering fundamentals.'),
 ('cccccccc-0000-4000-8000-000000000002', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'PO2', 'Problem analysis: identify, formulate and analyse complex problems.'),
 ('cccccccc-0000-4000-8000-000000000003', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'PO3', 'Design/development of solutions with consideration for public health and safety.'),
 ('cccccccc-0000-4000-8000-000000000004', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'PO4', 'Conduct investigations of complex problems using research-based methods.'),
 ('cccccccc-0000-4000-8000-000000000005', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'PO5', 'Modern tool usage: create, select and apply appropriate techniques and tools.');

INSERT INTO obe_course_outcomes (id, institution_id, subject_id, code, statement) VALUES
 ('cccccccc-0000-4000-8000-000000000101', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601', 'CO1', 'Analyse the time and space complexity of fundamental data structures.'),
 ('cccccccc-0000-4000-8000-000000000102', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601', 'CO2', 'Implement linear data structures and their operations.'),
 ('cccccccc-0000-4000-8000-000000000103', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601', 'CO3', 'Choose appropriate structures for a given problem.'),
 ('cccccccc-0000-4000-8000-000000000104', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601', 'CO4', 'Apply hashing and tree techniques to real datasets.');

INSERT INTO obe_co_po_mappings (institution_id, course_outcome_id, program_outcome_id, level) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000101', 'cccccccc-0000-4000-8000-000000000001', 3),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000101', 'cccccccc-0000-4000-8000-000000000002', 2),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000102', 'cccccccc-0000-4000-8000-000000000001', 2),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000102', 'cccccccc-0000-4000-8000-000000000003', 3),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000103', 'cccccccc-0000-4000-8000-000000000002', 3),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000103', 'cccccccc-0000-4000-8000-000000000004', 1),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'cccccccc-0000-4000-8000-000000000104', 'cccccccc-0000-4000-8000-000000000005', 3);

INSERT INTO obe_attainment (institution_id, term_id, subject_id, course_outcome_id, attainment_bp, method) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000601', 'cccccccc-0000-4000-8000-000000000101', 7800, 'direct'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000601', 'cccccccc-0000-4000-8000-000000000102', 6600, 'direct'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000601', 'cccccccc-0000-4000-8000-000000000103', 7200, 'direct'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000601', 'cccccccc-0000-4000-8000-000000000104', 5400, 'direct');

SELECT set_config('app.tenant_id', '', false);

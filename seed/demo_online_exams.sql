-- Demo question bank and one open online exam. Guarded by seed.rs.

SELECT set_config('app.tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', false);

INSERT INTO question_bank
  (id, institution_id, subject_id, question, kind, options, answer, marks, difficulty, tags, created_by)
VALUES
 ('dddddddd-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'Which structure offers O(1) average-case lookup?', 'mcq',
  '["Array","Hash table","Linked list","Stack"]'::jsonb, '{"correct":[1]}'::jsonb, 2, 'easy', ARRAY['hashing'], 'aaaaaaaa-0000-4000-8000-000000000806'),
 ('dddddddd-0000-4000-8000-000000000002', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'Which of these are linear data structures?', 'multi',
  '["Array","Tree","Queue","Graph"]'::jsonb, '{"correct":[0,2]}'::jsonb, 3, 'medium', ARRAY['basics'], 'aaaaaaaa-0000-4000-8000-000000000806'),
 ('dddddddd-0000-4000-8000-000000000003', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'Worst-case time to search an unbalanced BST?', 'mcq',
  '["O(1)","O(log n)","O(n)","O(n log n)"]'::jsonb, '{"correct":[2]}'::jsonb, 2, 'medium', ARRAY['trees'], 'aaaaaaaa-0000-4000-8000-000000000806'),
 ('dddddddd-0000-4000-8000-000000000004', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'A stack follows which order?', 'mcq',
  '["FIFO","LIFO","Priority","Random"]'::jsonb, '{"correct":[1]}'::jsonb, 1, 'easy', ARRAY['stack'], 'aaaaaaaa-0000-4000-8000-000000000806'),
 ('dddddddd-0000-4000-8000-000000000005', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'Which are hash collision strategies?', 'multi',
  '["Chaining","Open addressing","Bubbling","Quadratic probing"]'::jsonb, '{"correct":[0,1,3]}'::jsonb, 3, 'hard', ARRAY['hashing'], 'aaaaaaaa-0000-4000-8000-000000000806'),
 ('dddddddd-0000-4000-8000-000000000006', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601',
  'Amortized cost of push on a dynamic array?', 'mcq',
  '["O(1)","O(log n)","O(n)","O(n^2)"]'::jsonb, '{"correct":[0]}'::jsonb, 2, 'medium', ARRAY['complexity'], 'aaaaaaaa-0000-4000-8000-000000000806');

INSERT INTO online_exams
  (id, institution_id, title, questions, duration_minutes, opens_at, closes_at, shuffle, proctoring)
VALUES
 ('dddddddd-0000-4000-8000-0000000000e1', 'aaaaaaaa-0000-4000-8000-000000000001',
  'Data Structures · Online Quiz 1',
  '[
    {"id":"dddddddd-0000-4000-8000-000000000001","question":"Which structure offers O(1) average-case lookup?","kind":"mcq","options":["Array","Hash table","Linked list","Stack"],"correct":[1],"marks":2},
    {"id":"dddddddd-0000-4000-8000-000000000002","question":"Which of these are linear data structures?","kind":"multi","options":["Array","Tree","Queue","Graph"],"correct":[0,2],"marks":3},
    {"id":"dddddddd-0000-4000-8000-000000000003","question":"Worst-case time to search an unbalanced BST?","kind":"mcq","options":["O(1)","O(log n)","O(n)","O(n log n)"],"correct":[2],"marks":2},
    {"id":"dddddddd-0000-4000-8000-000000000004","question":"A stack follows which order?","kind":"mcq","options":["FIFO","LIFO","Priority","Random"],"correct":[1],"marks":1},
    {"id":"dddddddd-0000-4000-8000-000000000005","question":"Which are hash collision strategies?","kind":"multi","options":["Chaining","Open addressing","Bubbling","Quadratic probing"],"correct":[0,1,3],"marks":3},
    {"id":"dddddddd-0000-4000-8000-000000000006","question":"Amortized cost of push on a dynamic array?","kind":"mcq","options":["O(1)","O(log n)","O(n)","O(n^2)"],"correct":[0],"marks":2}
  ]'::jsonb,
  30, now() - interval '1 hour', now() + interval '30 days', true,
  '{"tab_switch_logging":true}'::jsonb);

SELECT set_config('app.tenant_id', '', false);

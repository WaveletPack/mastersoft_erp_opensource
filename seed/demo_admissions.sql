-- Demo admissions cycle with applicants. Runs only when the institution has
-- no admission cycles (guarded by seed.rs).

SELECT set_config('app.tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', false);

INSERT INTO admission_cycles
  (id, institution_id, program_id, academic_year_id, name, application_fee, opens_on, closes_on,
   seat_matrix, merit_rules, form_schema, status)
VALUES
  ('aaaaaaaa-0000-4000-8000-000000000f01', 'aaaaaaaa-0000-4000-8000-000000000001',
   'aaaaaaaa-0000-4000-8000-000000000401', 'aaaaaaaa-0000-4000-8000-000000000201',
   'B.Tech CSE · 2026 Admissions', 50000, CURRENT_DATE - 20, CURRENT_DATE + 20,
   '{"total":120,"reserved":{"sc":18,"st":9,"obc":32,"ews":12}}'::jsonb,
   '{"academic":4000,"entrance":4000,"interview":2000}'::jsonb,
   '[{"name":"full_name","label":"Full name","kind":"text","required":true},
     {"name":"email","label":"Email","kind":"email","required":true},
     {"name":"phone","label":"Phone","kind":"tel","required":false},
     {"name":"category","label":"Category","kind":"select","options":["general","ews","obc","sc","st","pwd"]},
     {"name":"academic_scores","label":"Class 12 marks","kind":"percent","required":true}]'::jsonb,
   'open');

INSERT INTO applicants
  (institution_id, cycle_id, application_no, full_name, email, phone, category, status,
   academic_scores, entrance_score, interview_score, submitted_at)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001',
       'aaaaaaaa-0000-4000-8000-000000000f01',
       'APP-2026-' || lpad(i::text, 4, '0'),
       (ARRAY['Ishaan','Ananya','Kabir','Diya','Arjun','Saanvi','Rohan','Meera','Vivaan','Anika',
              'Karthik','Pooja','Rahul','Sneha','Yash','Tanvi','Neel','Aisha','Manav','Sara',
              'Harsh','Naina','Aditi','Veer'])[i] || ' ' ||
       (ARRAY['Sharma','Nair','Patel','Reddy','Iyer','Kulkarni','Gupta','Bose'])[1 + (i % 8)],
       'applicant' || i || '@example.test',
       '99' || lpad((30000000 + i)::text, 8, '0'),
       (ARRAY['general','obc','sc','st','ews','pwd'])[1 + (i % 6)],
       CASE WHEN i % 7 = 0 THEN 'verified' WHEN i % 11 = 0 THEN 'rejected' ELSE 'submitted' END,
       jsonb_build_object('percentage', 6000 + (i * 137) % 3500),
       5500 + (i * 211) % 4000,
       5000 + (i * 173) % 4500,
       now() - (i || ' days')::interval
FROM generate_series(1, 24) AS i;

SELECT set_config('app.tenant_id', '', false);

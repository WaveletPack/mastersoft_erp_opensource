-- Demo staff and salary structures. Runs only when the institution has no
-- staff rows (guarded by seed.rs).

SELECT set_config('app.tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', false);

INSERT INTO staff
  (id, institution_id, user_id, department_id, employee_no, designation,
   employment_type, joining_date, status, qualification)
VALUES
 ('bbbbbbbb-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000802', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-001', 'Registrar', 'full_time', '2020-06-01', 'active', 'M.A. Higher Education'),
 ('bbbbbbbb-0000-4000-8000-000000000002', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000803', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-002', 'Chief Accountant', 'full_time', '2019-04-15', 'active', 'M.Com'),
 ('bbbbbbbb-0000-4000-8000-000000000003', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000804', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-003', 'Exam Controller', 'full_time', '2021-07-01', 'active', 'Ph.D.'),
 ('bbbbbbbb-0000-4000-8000-000000000004', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000805', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-004', 'Head of Department', 'full_time', '2018-01-10', 'active', 'Ph.D.'),
 ('bbbbbbbb-0000-4000-8000-000000000005', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000806', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-005', 'Assistant Professor', 'full_time', '2022-08-01', 'active', 'M.Tech'),
 ('bbbbbbbb-0000-4000-8000-000000000006', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000807', 'aaaaaaaa-0000-4000-8000-000000000304', 'NIT-EMP-006', 'Librarian', 'full_time', '2020-02-20', 'active', 'M.Lib.Sc'),
 ('bbbbbbbb-0000-4000-8000-000000000007', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000808', 'aaaaaaaa-0000-4000-8000-000000000301', 'NIT-EMP-007', 'Hostel Warden', 'full_time', '2021-11-05', 'active', 'M.A.'),
 ('bbbbbbbb-0000-4000-8000-000000000008', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080a', 'aaaaaaaa-0000-4000-8000-000000000304', 'NIT-EMP-008', 'HR Manager', 'full_time', '2019-09-12', 'active', 'MBA');

INSERT INTO salary_structures
  (institution_id, staff_id, name, earnings, deductions, effective_from, is_active)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', id::uuid, 'Default structure',
       ('[{"name":"Basic","amount":' || base || '},
          {"name":"HRA","amount":' || (base * 40 / 100) || '},
          {"name":"Special Allowance","amount":' || (base * 30 / 100) || '}]')::jsonb,
       '[{"name":"Canteen","amount":50000}]'::jsonb,
       '2025-04-01', true
FROM (VALUES
  ('bbbbbbbb-0000-4000-8000-000000000001', 6000000),
  ('bbbbbbbb-0000-4000-8000-000000000002', 5500000),
  ('bbbbbbbb-0000-4000-8000-000000000003', 5200000),
  ('bbbbbbbb-0000-4000-8000-000000000004', 9000000),
  ('bbbbbbbb-0000-4000-8000-000000000005', 4800000),
  ('bbbbbbbb-0000-4000-8000-000000000006', 3800000),
  ('bbbbbbbb-0000-4000-8000-000000000007', 3600000),
  ('bbbbbbbb-0000-4000-8000-000000000008', 5000000)
) AS t(id, base);

INSERT INTO leave_types (institution_id, name, code, annual_quota, is_paid) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'Casual leave', 'CL', 12, true),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'Earned leave', 'EL', 15, true),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'Medical leave', 'ML', 10, true),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'Leave without pay', 'LWP', 0, false);

INSERT INTO statutory_rules (institution_id, name, config, effective_from)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'India FY 2026-27',
        '{"pf_rate":1200,"pf_wage_cap":1500000,"esi_rate":75,"esi_gross_limit":2100000,
          "professional_tax":20000,"standard_deduction":5000000,
          "tds_slabs":[{"up_to":30000000,"rate":0},{"up_to":60000000,"rate":500},
                       {"up_to":90000000,"rate":1000},{"up_to":null,"rate":2000}]}'::jsonb,
        '2026-04-01');

SELECT set_config('app.tenant_id', '', false);

-- Question paper module for the demo institution: permissions, settings and
-- two extra faculty accounts so a department can nominate three experts.
-- Every statement is idempotent; this runs on each startup.

INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, 'question_papers:view'
FROM roles r
WHERE r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, m || ':' || a
FROM roles r
CROSS JOIN unnest(ARRAY['question_papers']) AS m
CROSS JOIN unnest(ARRAY['create','update','approve','manage']) AS a
WHERE r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND r.name = 'exam_controller'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, 'question_papers:update'
FROM roles r
WHERE r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND r.name = 'faculty'
ON CONFLICT DO NOTHING;

-- Heads of department nominate experts and revise scrutinized papers.
INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, 'question_papers:approve'
FROM roles r
WHERE r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND r.name = 'hod'
ON CONFLICT DO NOTHING;

INSERT INTO users (id, institution_id, email, display_name, password_hash)
VALUES
 ('aaaaaaaa-0000-4000-8000-00000000080f', 'aaaaaaaa-0000-4000-8000-000000000001',
  'faculty2@demo.campusrs.test', 'Dr. Kavya Rao',
  '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY'),
 ('aaaaaaaa-0000-4000-8000-000000000810', 'aaaaaaaa-0000-4000-8000-000000000001',
  'faculty3@demo.campusrs.test', 'Dr. Arjun Menon',
  '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY')
ON CONFLICT DO NOTHING;

INSERT INTO user_roles (institution_id, user_id, role_id) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080f', 'aaaaaaaa-0000-4000-8000-000000000707'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000810', 'aaaaaaaa-0000-4000-8000-000000000707')
ON CONFLICT DO NOTHING;

INSERT INTO staff (institution_id, user_id, department_id, employee_no, designation, joining_date, status)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', v.user_id, d.id, v.employee_no, v.designation,
       date '2022-06-01', 'active'
FROM (VALUES
    ('aaaaaaaa-0000-4000-8000-00000000080f'::uuid, 'NIT-EMP-101', 'Associate Professor'),
    ('aaaaaaaa-0000-4000-8000-000000000810'::uuid, 'NIT-EMP-102', 'Assistant Professor')
) AS v(user_id, employee_no, designation)
JOIN departments d
  ON d.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001' AND d.code = 'CSE'
ON CONFLICT (institution_id, employee_no) DO NOTHING;

INSERT INTO qp_settings (institution_id, current_semester, upload_permission, updated_by)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'odd', true, 'aaaaaaaa-0000-4000-8000-000000000804')
ON CONFLICT (institution_id) DO NOTHING;

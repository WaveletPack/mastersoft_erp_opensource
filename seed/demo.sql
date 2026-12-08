-- CampusRS demo seed: one institution with academic structure, users for
-- every role, students, fees, attendance, exams, library, hostel, transport,
-- LMS, placements, helpdesk and announcements.
--
-- Idempotency is handled by the caller: this file runs only when the demo
-- institution does not exist, inside one transaction.
-- Demo password for every account: Campus@123

SELECT set_config('app.tenant_id', 'aaaaaaaa-0000-4000-8000-000000000001', true);

INSERT INTO institutions (id, slug, name, short_name, address, settings)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'campusrs-demo',
        'Nalanda Institute of Technology', 'NIT',
        '{"city":"Pune","state":"Maharashtra","country":"India"}',
        '{"accent":"vermilion","density":"comfortable","latemode":false}');

INSERT INTO campuses (id, institution_id, name, code)
VALUES ('aaaaaaaa-0000-4000-8000-000000000101', 'aaaaaaaa-0000-4000-8000-000000000001', 'Main Campus', 'MAIN');

INSERT INTO academic_years (id, institution_id, label, starts_on, ends_on, is_current)
VALUES ('aaaaaaaa-0000-4000-8000-000000000201', 'aaaaaaaa-0000-4000-8000-000000000001', '2026-2027', '2026-07-01', '2027-06-30', true);

INSERT INTO terms (id, institution_id, academic_year_id, name, sequence, starts_on, ends_on, is_current)
VALUES
 ('aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000201', 'Semester 1', 1, '2026-07-01', '2026-12-15', true),
 ('aaaaaaaa-0000-4000-8000-000000000203', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000201', 'Semester 2', 2, '2027-01-05', '2027-06-10', false);

INSERT INTO departments (id, institution_id, campus_id, name, code) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000301', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000101', 'Computer Science & Engineering', 'CSE'),
 ('aaaaaaaa-0000-4000-8000-000000000302', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000101', 'Electronics & Communication', 'ECE'),
 ('aaaaaaaa-0000-4000-8000-000000000303', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000101', 'School of Management', 'MBA'),
 ('aaaaaaaa-0000-4000-8000-000000000304', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000101', 'Basic Sciences', 'SCI');

INSERT INTO programs (id, institution_id, department_id, name, code, level, duration_terms, credits_required) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000401', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000301', 'B.Tech Computer Science', 'BTECH-CSE', 'undergraduate', 8, 160),
 ('aaaaaaaa-0000-4000-8000-000000000402', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000302', 'B.Tech Electronics', 'BTECH-ECE', 'undergraduate', 8, 160),
 ('aaaaaaaa-0000-4000-8000-000000000403', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000303', 'Bachelor of Business Administration', 'BBA', 'undergraduate', 6, 120),
 ('aaaaaaaa-0000-4000-8000-000000000404', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000304', 'B.Sc Data Science', 'BSC-DS', 'undergraduate', 6, 120);

INSERT INTO batches (id, institution_id, program_id, academic_year_id, name)
VALUES ('aaaaaaaa-0000-4000-8000-000000000501', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'aaaaaaaa-0000-4000-8000-000000000201', 'CSE 2026');

INSERT INTO sections (id, institution_id, batch_id, name, capacity) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000502', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000501', 'A', 60),
 ('aaaaaaaa-0000-4000-8000-000000000503', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000501', 'B', 60);

INSERT INTO subjects (id, institution_id, program_id, name, code, credits, subject_type) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000601', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Data Structures & Algorithms', 'CS201', 4, 'core'),
 ('aaaaaaaa-0000-4000-8000-000000000602', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Database Systems', 'CS202', 4, 'core'),
 ('aaaaaaaa-0000-4000-8000-000000000603', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Operating Systems', 'CS203', 3, 'core'),
 ('aaaaaaaa-0000-4000-8000-000000000604', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Computer Networks', 'CS204', 3, 'core'),
 ('aaaaaaaa-0000-4000-8000-000000000605', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Discrete Mathematics', 'MA201', 3, 'core'),
 ('aaaaaaaa-0000-4000-8000-000000000606', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Data Structures Lab', 'CS251', 2, 'lab'),
 ('aaaaaaaa-0000-4000-8000-000000000607', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Database Systems Lab', 'CS252', 2, 'lab'),
 ('aaaaaaaa-0000-4000-8000-000000000608', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'Communication Skills', 'HS201', 2, 'audit');

-- ------------------------------------------------------------------- roles
INSERT INTO roles (id, institution_id, name, label, is_system, template) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000701', 'aaaaaaaa-0000-4000-8000-000000000001', 'super_admin', 'Super Admin', true, 'super_admin'),
 ('aaaaaaaa-0000-4000-8000-000000000702', 'aaaaaaaa-0000-4000-8000-000000000001', 'institution_admin', 'Institution Admin', true, 'institution_admin'),
 ('aaaaaaaa-0000-4000-8000-000000000703', 'aaaaaaaa-0000-4000-8000-000000000001', 'registrar', 'Registrar / Admissions Officer', true, 'registrar'),
 ('aaaaaaaa-0000-4000-8000-000000000704', 'aaaaaaaa-0000-4000-8000-000000000001', 'accountant', 'Accountant', true, 'accountant'),
 ('aaaaaaaa-0000-4000-8000-000000000705', 'aaaaaaaa-0000-4000-8000-000000000001', 'exam_controller', 'Exam Controller', true, 'exam_controller'),
 ('aaaaaaaa-0000-4000-8000-000000000706', 'aaaaaaaa-0000-4000-8000-000000000001', 'hod', 'Head of Department', true, 'hod'),
 ('aaaaaaaa-0000-4000-8000-000000000707', 'aaaaaaaa-0000-4000-8000-000000000001', 'faculty', 'Faculty', true, 'faculty'),
 ('aaaaaaaa-0000-4000-8000-000000000708', 'aaaaaaaa-0000-4000-8000-000000000001', 'librarian', 'Librarian', true, 'librarian'),
 ('aaaaaaaa-0000-4000-8000-000000000709', 'aaaaaaaa-0000-4000-8000-000000000001', 'hostel_warden', 'Hostel Warden', true, 'hostel_warden'),
 ('aaaaaaaa-0000-4000-8000-00000000070a', 'aaaaaaaa-0000-4000-8000-000000000001', 'transport_manager', 'Transport Manager', true, 'transport_manager'),
 ('aaaaaaaa-0000-4000-8000-00000000070b', 'aaaaaaaa-0000-4000-8000-000000000001', 'hr_manager', 'HR Manager', true, 'hr_manager'),
 ('aaaaaaaa-0000-4000-8000-00000000070c', 'aaaaaaaa-0000-4000-8000-000000000001', 'student', 'Student', true, 'student'),
 ('aaaaaaaa-0000-4000-8000-00000000070d', 'aaaaaaaa-0000-4000-8000-000000000001', 'parent', 'Parent', true, 'parent'),
 ('aaaaaaaa-0000-4000-8000-00000000070e', 'aaaaaaaa-0000-4000-8000-000000000001', 'applicant', 'Applicant', true, 'applicant');

-- Every role can view every module by default; specific grants below add
-- write access. This keeps the demo predictable while still exercising RBAC.
INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, m || ':view'
FROM roles r
CROSS JOIN unnest(ARRAY['dashboard','institution','academic','users','roles','admissions','students','fees','accounting','attendance','timetable','exams','results','notifications','reports','hr','payroll','library','hostel','transport','lms','placement','alumni','inventory','events','helpdesk','obe','online_exams','accreditation','settings','audit','jobs']) AS m
WHERE r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001';

INSERT INTO role_permissions (institution_id, role_id, permission)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000702', m || ':' || a
FROM unnest(ARRAY['dashboard','institution','academic','users','roles','admissions','students','fees','accounting','attendance','timetable','exams','results','notifications','reports','hr','payroll','library','hostel','transport','lms','placement','alumni','inventory','events','helpdesk','obe','online_exams','accreditation','settings','audit','jobs']) AS m
CROSS JOIN unnest(ARRAY['create','update','delete','approve','export','import','manage','execute']) AS a;

INSERT INTO role_permissions (institution_id, role_id, permission) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000703', 'admissions:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000703', 'admissions:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000703', 'admissions:approve'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000703', 'students:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000703', 'students:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000704', 'fees:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000704', 'fees:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000704', 'fees:approve'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000704', 'accounting:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000705', 'exams:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000705', 'exams:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000705', 'results:publish'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000706', 'exams:approve'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000707', 'attendance:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000707', 'attendance:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000707', 'exams:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000707', 'lms:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000708', 'library:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000708', 'library:update'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000708', 'library:manage'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000709', 'hostel:manage'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070a', 'transport:manage'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070b', 'hr:manage'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070b', 'payroll:manage'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070c', 'lms:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070c', 'helpdesk:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070e', 'admissions:create'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000070e', 'admissions:update');

-- ------------------------------------------------------------------- users
INSERT INTO users (id, institution_id, email, display_name, password_hash, is_super_admin) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000801', 'aaaaaaaa-0000-4000-8000-000000000001', 'admin@demo.campusrs.test', 'Asha Menon', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', true),
 ('aaaaaaaa-0000-4000-8000-000000000802', 'aaaaaaaa-0000-4000-8000-000000000001', 'registrar@demo.campusrs.test', 'Rohan Deshpande', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000803', 'aaaaaaaa-0000-4000-8000-000000000001', 'accountant@demo.campusrs.test', 'Priya Iyer', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000804', 'aaaaaaaa-0000-4000-8000-000000000001', 'exam@demo.campusrs.test', 'Vikram Rao', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000805', 'aaaaaaaa-0000-4000-8000-000000000001', 'hod@demo.campusrs.test', 'Dr. Sunita Kulkarni', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000806', 'aaaaaaaa-0000-4000-8000-000000000001', 'faculty@demo.campusrs.test', 'Arjun Nair', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000807', 'aaaaaaaa-0000-4000-8000-000000000001', 'librarian@demo.campusrs.test', 'Meera Joshi', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000808', 'aaaaaaaa-0000-4000-8000-000000000001', 'warden@demo.campusrs.test', 'Kavita Sharma', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-000000000809', 'aaaaaaaa-0000-4000-8000-000000000001', 'transport@demo.campusrs.test', 'Suresh Patil', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-00000000080a', 'aaaaaaaa-0000-4000-8000-000000000001', 'hr@demo.campusrs.test', 'Neha Gupta', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-00000000080b', 'aaaaaaaa-0000-4000-8000-000000000001', 'student@demo.campusrs.test', 'Ishaan Verma', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-00000000080c', 'aaaaaaaa-0000-4000-8000-000000000001', 'parent@demo.campusrs.test', 'Deepa Verma', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false),
 ('aaaaaaaa-0000-4000-8000-00000000080d', 'aaaaaaaa-0000-4000-8000-000000000001', 'applicant@demo.campusrs.test', 'Aarav Singh', '$argon2id$v=19$m=19456,t=2,p=1$Y2FtcHVzcnMtZGVtby1z$maggTNVyJIgnNRZPkqOMlx/f4niGWdKhrz8wX0VpnoY', false);

INSERT INTO user_roles (institution_id, user_id, role_id) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000801', 'aaaaaaaa-0000-4000-8000-000000000701'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000802', 'aaaaaaaa-0000-4000-8000-000000000703'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000803', 'aaaaaaaa-0000-4000-8000-000000000704'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000804', 'aaaaaaaa-0000-4000-8000-000000000705'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000805', 'aaaaaaaa-0000-4000-8000-000000000706'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000806', 'aaaaaaaa-0000-4000-8000-000000000707'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000807', 'aaaaaaaa-0000-4000-8000-000000000708'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000808', 'aaaaaaaa-0000-4000-8000-000000000709'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000809', 'aaaaaaaa-0000-4000-8000-00000000070a'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080a', 'aaaaaaaa-0000-4000-8000-00000000070b'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080b', 'aaaaaaaa-0000-4000-8000-00000000070c'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080c', 'aaaaaaaa-0000-4000-8000-00000000070d'),
 ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080d', 'aaaaaaaa-0000-4000-8000-00000000070e');

-- ---------------------------------------------------------------- students
INSERT INTO students
  (institution_id, program_id, batch_id, section_id, admission_number, roll_number,
   full_name, email, phone, category, status, admitted_on, date_of_birth, gender)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001',
       'aaaaaaaa-0000-4000-8000-000000000401',
       'aaaaaaaa-0000-4000-8000-000000000501',
       CASE WHEN i % 2 = 1 THEN 'aaaaaaaa-0000-4000-8000-000000000502'::uuid ELSE 'aaaaaaaa-0000-4000-8000-000000000503'::uuid END,
       'NIT2026' || lpad(i::text, 4, '0'),
       'CSE26' || lpad(i::text, 3, '0'),
       (ARRAY['Aarav','Vivaan','Aditya','Diya','Ananya','Ishaan','Kavya','Riya','Arjun','Saanvi',
              'Kabir','Meera','Rohan','Anika','Dev','Nisha','Karthik','Pooja','Rahul','Sneha',
              'Yash','Tanvi','Om','Ira','Neel','Aisha','Manav','Sara','Harsh','Naina',
              'Aditi','Veer','Maya','Kunal','Zoya','Rehan','Lakshmi','Aryan','Kiara','Siddharth'])[i] || ' ' ||
       (ARRAY['Sharma','Verma','Patel','Nair','Reddy','Iyer','Joshi','Gupta','Kulkarni','Singh','Mehta','Bose'])[1 + (i % 12)],
       'student' || i || '@demo.campusrs.test',
       '98' || lpad((10000000 + i)::text, 8, '0'),
       (ARRAY['general','obc','sc','st','ews'])[1 + (i % 5)],
       CASE WHEN i % 17 = 0 THEN 'withdrawn' ELSE 'active' END,
       CURRENT_DATE - (120 + i),
       DATE '2006-01-01' + ((i * 11) % 300),
       CASE WHEN i % 2 = 0 THEN 'male' ELSE 'female' END
FROM generate_series(1, 40) AS i;

INSERT INTO student_guardians (institution_id, student_id, name, relation, phone, is_primary)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', id, 'Guardian of ' || admission_number, 'guardian',
       '97' || right('20000000' || lpad(admission_number, 8, '0'), 8), true
FROM students WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001';

UPDATE students SET user_id = 'aaaaaaaa-0000-4000-8000-00000000080b'
WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND admission_number = 'NIT20260001';

-- ------------------------------------------------------------------- fees
INSERT INTO fee_structures (id, institution_id, program_id, academic_year_id, name, components, tax_lines)
VALUES ('aaaaaaaa-0000-4000-8000-000000000901', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'aaaaaaaa-0000-4000-8000-000000000201', 'B.Tech CSE 2026-27',
        '[{"name":"Tuition","amount":5000000,"tax_rate":0},{"name":"Lab","amount":500000,"tax_rate":1800},{"name":"Library","amount":100000,"tax_rate":0}]'::jsonb,
        '[{"name":"GST","rate":1800}]'::jsonb);

WITH numbered AS (
  SELECT id, row_number() OVER (ORDER BY admission_number) AS rn
  FROM students WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
)
INSERT INTO fee_invoices
  (institution_id, student_id, structure_id, academic_year_id, term_id, invoice_number,
   issued_on, due_on, base_minor, tax_minor, total_minor, paid_minor, status)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', id, 'aaaaaaaa-0000-4000-8000-000000000901',
       'aaaaaaaa-0000-4000-8000-000000000201', 'aaaaaaaa-0000-4000-8000-000000000202',
       'INV-2026-' || lpad(rn::text, 5, '0'),
       CURRENT_DATE - 30, CURRENT_DATE + 15, 5600000, 1008000, 6608000,
       CASE WHEN rn % 3 = 0 THEN 6608000 WHEN rn % 3 = 1 THEN 3304000 ELSE 0 END,
       CASE WHEN rn % 3 = 0 THEN 'paid' WHEN rn % 3 = 1 THEN 'partially_paid' ELSE 'issued' END
FROM numbered;

INSERT INTO fee_payments
  (institution_id, invoice_id, student_id, receipt_number, amount_minor, method, status, paid_at, recorded_by)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', i.id, i.student_id,
       'RCPT-' || right(i.invoice_number, 5), i.paid_minor,
       CASE WHEN right(i.invoice_number, 5)::int % 2 = 0 THEN 'upi' ELSE 'cash' END,
       'success', now(), 'aaaaaaaa-0000-4000-8000-000000000803'
FROM fee_invoices i
WHERE i.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001' AND i.paid_minor > 0;

-- -------------------------------------------------------------- timetable
INSERT INTO timetable_entries
  (institution_id, term_id, section_id, subject_id, faculty_user_id, weekday, start_minute, end_minute)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000202',
       'aaaaaaaa-0000-4000-8000-000000000502', s.id,
       'aaaaaaaa-0000-4000-8000-000000000806', d, 540 + (s.rn - 1) * 60, 600 + (s.rn - 1) * 60
FROM (SELECT id, row_number() OVER (ORDER BY code) AS rn FROM subjects
      WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001') s
CROSS JOIN generate_series(1, 5) AS d;

-- ------------------------------------------------------------- attendance
INSERT INTO attendance_sessions
  (id, institution_id, section_id, subject_id, faculty_user_id, session_date, slot_start, slot_end, status, marked_at)
VALUES ('aaaaaaaa-0000-4000-8000-000000000b01', 'aaaaaaaa-0000-4000-8000-000000000001',
        'aaaaaaaa-0000-4000-8000-000000000502', 'aaaaaaaa-0000-4000-8000-000000000602',
        'aaaaaaaa-0000-4000-8000-000000000806', CURRENT_DATE - 3, 540, 600, 'submitted', now());

INSERT INTO attendance_records (institution_id, session_id, student_id, mark, recorded_by)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000b01', s.id,
       CASE WHEN (row_number() OVER (ORDER BY s.admission_number)) % 5 = 0 THEN 'absent' ELSE 'present' END,
       'aaaaaaaa-0000-4000-8000-000000000806'
FROM students s
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND s.section_id = 'aaaaaaaa-0000-4000-8000-000000000502';

-- ------------------------------------------------------------------ exams
INSERT INTO grading_scales (id, institution_id, name, bands, is_default)
VALUES ('aaaaaaaa-0000-4000-8000-000000000a01', 'aaaaaaaa-0000-4000-8000-000000000001', 'CBCS 10-point',
        '[{"grade":"O","min_percentage":9000,"points":10,"description":"Outstanding"},
          {"grade":"A+","min_percentage":8000,"points":9,"description":"Excellent"},
          {"grade":"A","min_percentage":7000,"points":8,"description":"Very good"},
          {"grade":"B+","min_percentage":6000,"points":7,"description":"Good"},
          {"grade":"B","min_percentage":5000,"points":6,"description":"Above average"},
          {"grade":"C","min_percentage":4000,"points":5,"description":"Average"},
          {"grade":"P","min_percentage":3500,"points":4,"description":"Pass"},
          {"grade":"F","min_percentage":0,"points":0,"description":"Fail"}]'::jsonb, true);

INSERT INTO exam_schemes (id, institution_id, program_id, term_id, name, components)
VALUES ('aaaaaaaa-0000-4000-8000-000000000a02', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000401', 'aaaaaaaa-0000-4000-8000-000000000202', 'Semester 1 End Examination',
        '[{"name":"Internal","max_marks":30,"weight":2500},{"name":"External","max_marks":70,"weight":7500}]'::jsonb);

INSERT INTO exam_events (id, institution_id, scheme_id, subject_id, name, exam_type, exam_date, max_marks, status) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000a11', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000a02', 'aaaaaaaa-0000-4000-8000-000000000601', 'Data Structures End Semester', 'external', CURRENT_DATE + 10, 100, 'completed'),
 ('aaaaaaaa-0000-4000-8000-000000000a12', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000a02', 'aaaaaaaa-0000-4000-8000-000000000602', 'Database Systems End Semester', 'external', CURRENT_DATE + 12, 100, 'completed'),
 ('aaaaaaaa-0000-4000-8000-000000000a13', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000a02', 'aaaaaaaa-0000-4000-8000-000000000603', 'Operating Systems End Semester', 'external', CURRENT_DATE + 14, 100, 'scheduled');

INSERT INTO marks (institution_id, exam_event_id, student_id, obtained, max_marks)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000a11', s.id,
       (35 + ((row_number() OVER (ORDER BY s.admission_number)) * 7) % 60)::numeric, 100
FROM students s
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
LIMIT 20;

INSERT INTO marks (institution_id, exam_event_id, student_id, obtained, max_marks)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000a12', s.id,
       (30 + ((row_number() OVER (ORDER BY s.admission_number)) * 11) % 65)::numeric, 100
FROM students s
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
LIMIT 20;

INSERT INTO results (institution_id, student_id, term_id, sgpa_hundredths, cgpa_hundredths, credits_earned, status, published_at)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', s.id, 'aaaaaaaa-0000-4000-8000-000000000202',
       650 + ((row_number() OVER (ORDER BY s.admission_number)) * 13) % 300,
       640 + ((row_number() OVER (ORDER BY s.admission_number)) * 9) % 300,
       20, 'published', now()
FROM students s
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
LIMIT 20;

-- ---------------------------------------------------------------- library
INSERT INTO library_books (institution_id, isbn, title, author, publisher, category)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', b.isbn, b.title, b.author, 'Campus Press', b.category
FROM (VALUES
  ('978-93-00001001', 'The Pragmatic Programmer', 'Hunt & Thomas', 'Technology'),
  ('978-93-00001002', 'Designing Data-Intensive Applications', 'Martin Kleppmann', 'Technology'),
  ('978-93-00001003', 'Introduction to Algorithms', 'Cormen et al.', 'Technology'),
  ('978-93-00001004', 'Operating System Concepts', 'Silberschatz', 'Technology'),
  ('978-93-00001005', 'Database System Concepts', 'Silberschatz', 'Technology'),
  ('978-93-00001006', 'Clean Architecture', 'Robert C. Martin', 'Technology'),
  ('978-93-00001007', 'The Rust Programming Language', 'Klabnik & Nichols', 'Technology'),
  ('978-93-00001008', 'Financial Accounting', 'Kimmel', 'Management'),
  ('978-93-00001009', 'Organizational Behavior', 'Robbins', 'Management'),
  ('978-93-00001010', 'Linear Algebra Done Right', 'Sheldon Axler', 'Mathematics')
) AS b(isbn, title, author, category);

INSERT INTO library_copies (institution_id, book_id, barcode, accession_no, price_minor)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', b.id,
       'LIB-' || lpad(b.rn::text, 3, '0') || '-' || lpad(c::text, 2, '0'),
       'ACC-' || lpad(b.rn::text, 4, '0') || '-' || lpad(c::text, 2, '0'),
       45000
FROM (SELECT id, row_number() OVER (ORDER BY title) AS rn FROM library_books
      WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001') b
CROSS JOIN generate_series(1, 3) AS c;

INSERT INTO library_members (institution_id, user_id, member_type, card_no)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080b', 'student', 'LIB-STU-001');

INSERT INTO library_loans (institution_id, copy_id, member_id, due_on, status)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', c.id, m.id, CURRENT_DATE + 7, 'issued'
FROM library_copies c, library_members m
WHERE c.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND m.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
LIMIT 1;

-- ----------------------------------------------------------------- hostel
WITH building AS (
  INSERT INTO hostel_buildings (institution_id, campus_id, name, code, gender)
  VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000101', 'Neelam Hostel', 'NH', 'male')
  RETURNING id
), rooms AS (
  INSERT INTO hostel_rooms (institution_id, building_id, room_number, floor, capacity, fee_minor)
  SELECT 'aaaaaaaa-0000-4000-8000-000000000001', b.id, 'N' || f || lpad(r::text, 2, '0'), f - 1, 3, 1500000
  FROM building b CROSS JOIN generate_series(1, 2) f CROSS JOIN generate_series(1, 4) r
  RETURNING id
)
INSERT INTO hostel_beds (institution_id, room_id, bed_label)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, 'B' || n
FROM rooms r CROSS JOIN generate_series(1, 3) n;

INSERT INTO hostel_allotments (institution_id, student_id, bed_id, academic_year_id)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', s.id, b.id, 'aaaaaaaa-0000-4000-8000-000000000201'
FROM students s, hostel_beds b
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND b.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND s.admission_number = 'NIT20260002'
LIMIT 1;

UPDATE hostel_beds SET status = 'occupied'
WHERE id IN (SELECT bed_id FROM hostel_allotments WHERE institution_id = 'aaaaaaaa-0000-4000-8000-000000000001');

-- -------------------------------------------------------------- transport
WITH route AS (
  INSERT INTO transport_routes (institution_id, name, code, start_point, end_point, fee_minor)
  VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'Kothrud – Campus', 'R1', 'Kothrud Depot', 'Main Campus', 1200000)
  RETURNING id
)
INSERT INTO transport_stops (institution_id, route_id, name, sequence)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', r.id, s.name, s.seq
FROM route r CROSS JOIN (VALUES ('Kothrud Depot', 1), ('Warje', 2), ('Baner', 3), ('Main Campus', 4)) AS s(name, seq);

INSERT INTO transport_allocations (institution_id, student_id, route_id, academic_year_id)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', s.id, r.id, 'aaaaaaaa-0000-4000-8000-000000000201'
FROM students s, transport_routes r
WHERE s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND r.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND s.admission_number = 'NIT20260003'
LIMIT 1;

-- -------------------------------------------------------------------- LMS
INSERT INTO lms_courses (id, institution_id, subject_id, section_id, term_id, faculty_user_id, title, description)
VALUES ('aaaaaaaa-0000-4000-8000-000000000c01', 'aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000601', 'aaaaaaaa-0000-4000-8000-000000000502', 'aaaaaaaa-0000-4000-8000-000000000202', 'aaaaaaaa-0000-4000-8000-000000000806', 'Data Structures · Section A', 'Weekly notes, labs and assignments.');

INSERT INTO lms_assignments (institution_id, course_id, title, instructions, due_at, max_marks)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000c01', 'Lab 1: Linked lists', 'Implement a singly linked list with tests.', now() + interval '7 days', 100);

INSERT INTO lms_discussions (institution_id, course_id, title, body, author_user_id)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-000000000c01', 'Week 1 questions', 'Post your questions about complexity analysis here.', 'aaaaaaaa-0000-4000-8000-000000000806');

-- --------------------------------------------------------------- placement
WITH company AS (
  INSERT INTO placement_companies (institution_id, name, sector)
  VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'Meridian Software', 'Technology')
  RETURNING id
)
INSERT INTO placement_drives (institution_id, company_id, title, drive_date, eligibility, positions, status)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', c.id, 'Graduate Engineer Trainee', CURRENT_DATE + 20,
       '{"min_cgpa":7.0,"branches":["CSE","ECE"]}'::jsonb,
       '[{"role":"GET","ctc_minor":8500000}]'::jsonb, 'open'
FROM company c;

INSERT INTO placement_applications (institution_id, drive_id, student_id)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', d.id, s.id
FROM placement_drives d, students s
WHERE d.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND s.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND s.admission_number = 'NIT20260004'
LIMIT 1;

-- --------------------------------------------------------------- helpdesk
INSERT INTO helpdesk_tickets (institution_id, requester_user_id, category, subject, description, priority, sla_due_at)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'aaaaaaaa-0000-4000-8000-00000000080b', 'fees', 'Receipt not visible', 'The UPI receipt for my last payment is missing.', 'high', now() + interval '4 hours');

-- ----------------------------------------------------------- announcements
INSERT INTO announcements (institution_id, title, body, audience, created_by)
VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'Semester 1 fee window open', 'Installments are due by 15 December. Pay online from Fees → Payments.', '{"roles":["student","parent"]}'::jsonb, 'aaaaaaaa-0000-4000-8000-000000000801');

INSERT INTO notifications (institution_id, recipient_user_id, title, body, category)
SELECT 'aaaaaaaa-0000-4000-8000-000000000001', u.id, 'Welcome to CampusRS',
       'Your demo institution is ready. Try Ctrl+K to jump anywhere.', 'general'
FROM users u
WHERE u.institution_id = 'aaaaaaaa-0000-4000-8000-000000000001'
  AND u.id IN ('aaaaaaaa-0000-4000-8000-000000000801','aaaaaaaa-0000-4000-8000-000000000802',
               'aaaaaaaa-0000-4000-8000-000000000803','aaaaaaaa-0000-4000-8000-000000000804',
               'aaaaaaaa-0000-4000-8000-000000000805','aaaaaaaa-0000-4000-8000-000000000806');

-- ---------------------------------------------------------------- accounting
-- Standard chart of accounts plus two illustrative posted vouchers.
INSERT INTO account_heads (institution_id, code, name, kind) VALUES
 ('aaaaaaaa-0000-4000-8000-000000000001', '1000', 'Cash', 'asset'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '1010', 'Bank', 'asset'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '1200', 'Accounts receivable', 'asset'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '2000', 'Accounts payable', 'liability'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '3000', 'Institution fund', 'equity'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '4000', 'Tuition income', 'income'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '4010', 'Hostel income', 'income'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '4020', 'Transport income', 'income'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '5000', 'Salaries', 'expense'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '5010', 'Utilities', 'expense'),
 ('aaaaaaaa-0000-4000-8000-000000000001', '5020', 'Maintenance', 'expense');

WITH voucher AS (
  INSERT INTO vouchers (institution_id, voucher_number, voucher_date, narration, total_minor, created_by)
  VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'V-DEMO-001', CURRENT_DATE - 10,
          'Fee collection deposited', 150000, 'aaaaaaaa-0000-4000-8000-000000000801')
  RETURNING id, institution_id
)
INSERT INTO voucher_lines (institution_id, voucher_id, account_head_id, debit_minor, credit_minor)
SELECT v.institution_id, v.id, h.id,
       CASE h.code WHEN '1000' THEN 150000 ELSE 0 END,
       CASE h.code WHEN '4000' THEN 150000 ELSE 0 END
FROM voucher v
JOIN account_heads h ON h.institution_id = v.institution_id AND h.code IN ('1000', '4000');

WITH voucher AS (
  INSERT INTO vouchers (institution_id, voucher_number, voucher_date, narration, total_minor, created_by)
  VALUES ('aaaaaaaa-0000-4000-8000-000000000001', 'V-DEMO-002', CURRENT_DATE - 3,
          'Monthly salary payment', 500000, 'aaaaaaaa-0000-4000-8000-000000000801')
  RETURNING id, institution_id
)
INSERT INTO voucher_lines (institution_id, voucher_id, account_head_id, debit_minor, credit_minor)
SELECT v.institution_id, v.id, h.id,
       CASE h.code WHEN '5000' THEN 500000 ELSE 0 END,
       CASE h.code WHEN '1010' THEN 500000 ELSE 0 END
FROM voucher v
JOIN account_heads h ON h.institution_id = v.institution_id AND h.code IN ('5000', '1010');

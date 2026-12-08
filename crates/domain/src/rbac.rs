//! Role-based access control.
//!
//! Permissions are `module:action` pairs. Built-in roles are templates; an
//! institution can create custom roles from any set of permissions, so checks
//! always operate on the resolved permission set, never on a role name.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use crate::error::{DomainError, DomainResult};

macro_rules! string_enum {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = DomainError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($text => Ok($name::$variant),)+
                    _ => Err(DomainError::field_validation("enum", format!("unknown {}: {s}", stringify!($name)))),
                }
            }
        }
    };
}

string_enum!(Module {
    Dashboard => "dashboard",
    Institution => "institution",
    Academic => "academic",
    Users => "users",
    Roles => "roles",
    Admissions => "admissions",
    Students => "students",
    Fees => "fees",
    Accounting => "accounting",
    Attendance => "attendance",
    Timetable => "timetable",
    Exams => "exams",
    QuestionPapers => "question_papers",
    Results => "results",
    Notifications => "notifications",
    Reports => "reports",
    Hr => "hr",
    Payroll => "payroll",
    Library => "library",
    Hostel => "hostel",
    Transport => "transport",
    Lms => "lms",
    Placement => "placement",
    Alumni => "alumni",
    Inventory => "inventory",
    Events => "events",
    Helpdesk => "helpdesk",
    Obe => "obe",
    OnlineExams => "online_exams",
    Accreditation => "accreditation",
    Settings => "settings",
    Audit => "audit",
    Jobs => "jobs",
});

string_enum!(Action {
    View => "view",
    Create => "create",
    Update => "update",
    Delete => "delete",
    Approve => "approve",
    Export => "export",
    Import => "import",
    Manage => "manage",
    Execute => "execute",
});

/// A single `module:action` grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Permission {
    pub module: Module,
    pub action: Action,
}

impl Permission {
    pub const fn new(module: Module, action: Action) -> Self {
        Self { module, action }
    }

    pub fn view(module: Module) -> Self {
        Self::new(module, Action::View)
    }

    pub fn manage(module: Module) -> Self {
        Self::new(module, Action::Manage)
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.module, self.action)
    }
}

impl FromStr for Permission {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (module, action) = s.split_once(':').ok_or_else(|| {
            DomainError::field_validation("permission", format!("invalid permission: {s}"))
        })?;
        Ok(Self {
            module: module.parse()?,
            action: action.parse()?,
        })
    }
}

/// Resolved grants for a session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionSet(BTreeSet<Permission>);

impl PermissionSet {
    pub fn new(permissions: impl IntoIterator<Item = Permission>) -> Self {
        Self(permissions.into_iter().collect())
    }

    pub fn empty() -> Self {
        Self(BTreeSet::new())
    }

    pub fn all() -> Self {
        let mut set = BTreeSet::new();
        for module in Module::ALL {
            for action in Action::ALL {
                set.insert(Permission::new(*module, *action));
            }
        }
        Self(set)
    }

    pub fn insert(&mut self, permission: Permission) {
        self.0.insert(permission);
    }

    pub fn contains(&self, permission: Permission) -> bool {
        self.0.contains(&permission)
    }

    pub fn can_view(&self, module: Module) -> bool {
        self.contains(Permission::view(module))
    }

    pub fn require(&self, permission: Permission) -> DomainResult<()> {
        if self.contains(permission) {
            Ok(())
        } else {
            Err(DomainError::forbidden(permission.to_string()))
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Permission> {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The thirteen product personas plus applicant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleKind {
    SuperAdmin,
    InstitutionAdmin,
    Registrar,
    Accountant,
    ExamController,
    Hod,
    Faculty,
    Librarian,
    HostelWarden,
    TransportManager,
    HrManager,
    Student,
    Parent,
    Applicant,
}

impl RoleKind {
    pub const ALL: &'static [RoleKind] = &[
        Self::SuperAdmin,
        Self::InstitutionAdmin,
        Self::Registrar,
        Self::Accountant,
        Self::ExamController,
        Self::Hod,
        Self::Faculty,
        Self::Librarian,
        Self::HostelWarden,
        Self::TransportManager,
        Self::HrManager,
        Self::Student,
        Self::Parent,
        Self::Applicant,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::SuperAdmin => "Super Admin",
            Self::InstitutionAdmin => "Institution Admin",
            Self::Registrar => "Registrar / Admissions Officer",
            Self::Accountant => "Accountant",
            Self::ExamController => "Exam Controller",
            Self::Hod => "Head of Department",
            Self::Faculty => "Faculty",
            Self::Librarian => "Librarian",
            Self::HostelWarden => "Hostel Warden",
            Self::TransportManager => "Transport Manager",
            Self::HrManager => "HR Manager",
            Self::Student => "Student",
            Self::Parent => "Parent",
            Self::Applicant => "Applicant",
        }
    }

    /// Default permission template for this role. Institutions may customise
    /// the grants stored against a role.
    pub fn permissions(self) -> PermissionSet {
        use Action::*;
        use Module::*;
        let mut set = PermissionSet::empty();
        let mut grant = |module: Module, actions: &[Action]| {
            for action in actions {
                set.insert(Permission::new(module, *action));
            }
        };
        match self {
            Self::SuperAdmin => set = PermissionSet::all(),
            Self::InstitutionAdmin => {
                for module in Module::ALL {
                    grant(
                        *module,
                        &[
                            View, Create, Update, Delete, Approve, Export, Import, Manage, Execute,
                        ],
                    );
                }
            }
            Self::Registrar => {
                grant(Institution, &[View]);
                grant(Academic, &[View, Create, Update, Import, Export]);
                grant(
                    Admissions,
                    &[View, Create, Update, Approve, Export, Import, Manage],
                );
                grant(Students, &[View, Create, Update, Export, Import, Approve]);
                grant(Reports, &[View, Export]);
                grant(Notifications, &[View, Create]);
                grant(Dashboard, &[View]);
            }
            Self::Accountant => {
                grant(
                    Fees,
                    &[View, Create, Update, Approve, Export, Import, Manage],
                );
                grant(Accounting, &[View, Create, Update, Approve, Export, Manage]);
                grant(Students, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
                grant(Notifications, &[View]);
            }
            Self::ExamController => {
                grant(
                    Exams,
                    &[
                        View, Create, Update, Delete, Approve, Export, Import, Manage,
                    ],
                );
                grant(
                    Results,
                    &[View, Create, Update, Approve, Export, Import, Manage],
                );
                grant(Students, &[View]);
                grant(Academic, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::Hod => {
                grant(Academic, &[View]);
                grant(Students, &[View, Export]);
                grant(Exams, &[View, Update, Approve]);
                grant(Results, &[View, Approve]);
                grant(Attendance, &[View, Approve]);
                grant(Timetable, &[View, Update]);
                grant(Hr, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
                grant(Obe, &[View, Manage]);
            }
            Self::Faculty => {
                grant(Students, &[View]);
                grant(Attendance, &[View, Create, Update]);
                grant(Timetable, &[View]);
                grant(Exams, &[View, Update]);
                grant(Results, &[View]);
                grant(Lms, &[View, Create, Update, Manage]);
                grant(Obe, &[View, Update]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::Librarian => {
                grant(
                    Library,
                    &[View, Create, Update, Approve, Export, Import, Manage],
                );
                grant(Students, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::HostelWarden => {
                grant(Hostel, &[View, Create, Update, Approve, Export, Manage]);
                grant(Students, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::TransportManager => {
                grant(Transport, &[View, Create, Update, Approve, Export, Manage]);
                grant(Students, &[View]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::HrManager => {
                grant(
                    Hr,
                    &[
                        View, Create, Update, Delete, Approve, Export, Import, Manage,
                    ],
                );
                grant(Payroll, &[View, Create, Update, Approve, Export, Manage]);
                grant(Reports, &[View, Export]);
                grant(Dashboard, &[View]);
            }
            Self::Student => {
                grant(Dashboard, &[View]);
                grant(Students, &[View]);
                grant(Fees, &[View]);
                grant(Attendance, &[View]);
                grant(Timetable, &[View]);
                grant(Results, &[View]);
                grant(Library, &[View]);
                grant(Lms, &[View, Create]);
                grant(Notifications, &[View]);
                grant(Exams, &[View]);
                grant(Placement, &[View, Create]);
                grant(Helpdesk, &[View, Create]);
            }
            Self::Parent => {
                grant(Dashboard, &[View]);
                grant(Students, &[View]);
                grant(Fees, &[View]);
                grant(Attendance, &[View]);
                grant(Results, &[View]);
                grant(Notifications, &[View]);
                grant(Timetable, &[View]);
            }
            Self::Applicant => {
                grant(Admissions, &[View, Create, Update]);
                grant(Notifications, &[View]);
            }
        }
        set
    }
}

impl fmt::Display for RoleKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::SuperAdmin => "super_admin",
            Self::InstitutionAdmin => "institution_admin",
            Self::Registrar => "registrar",
            Self::Accountant => "accountant",
            Self::ExamController => "exam_controller",
            Self::Hod => "hod",
            Self::Faculty => "faculty",
            Self::Librarian => "librarian",
            Self::HostelWarden => "hostel_warden",
            Self::TransportManager => "transport_manager",
            Self::HrManager => "hr_manager",
            Self::Student => "student",
            Self::Parent => "parent",
            Self::Applicant => "applicant",
        })
    }
}

impl FromStr for RoleKind {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|role| role.to_string() == s)
            .ok_or_else(|| DomainError::field_validation("role", format!("unknown role: {s}")))
    }
}

/// Modules shown in the navigation rail for a permission set.
pub fn visible_modules(perms: &PermissionSet) -> Vec<Module> {
    Module::ALL
        .iter()
        .copied()
        .filter(|m| perms.can_view(*m))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_strings_roundtrip() {
        let p = Permission::new(Module::Fees, Action::Create);
        assert_eq!(p.to_string(), "fees:create");
        assert_eq!("fees:create".parse::<Permission>().unwrap(), p);
        assert!("nope".parse::<Permission>().is_err());
        assert!("fees:teleport".parse::<Permission>().is_err());
    }

    #[test]
    fn super_admin_can_everything() {
        let set = RoleKind::SuperAdmin.permissions();
        for module in Module::ALL {
            assert!(set.can_view(*module));
            set.require(Permission::manage(*module)).unwrap();
        }
    }

    #[test]
    fn faculty_enters_marks_but_cannot_touch_payroll() {
        let set = RoleKind::Faculty.permissions();
        set.require(Permission::new(Module::Exams, Action::Update))
            .unwrap();
        assert!(set.require(Permission::view(Module::Payroll)).is_err());
    }

    #[test]
    fn student_is_read_only_outside_own_actions() {
        let set = RoleKind::Student.permissions();
        set.require(Permission::view(Module::Fees)).unwrap();
        assert!(!set.can_view(Module::Users));
        set.require(Permission::new(Module::Lms, Action::Create))
            .unwrap();
        assert!(
            set.require(Permission::new(Module::Fees, Action::Update))
                .is_err()
        );
    }

    #[test]
    fn custom_roles_compose_permissions() {
        let mut set = PermissionSet::empty();
        set.insert(Permission::view(Module::Library));
        assert!(set.can_view(Module::Library));
        assert!(!set.can_view(Module::Fees));
    }

    #[test]
    fn role_parsing_roundtrips() {
        for role in RoleKind::ALL {
            assert_eq!(role.to_string().parse::<RoleKind>().unwrap(), *role);
        }
    }

    #[test]
    fn visible_modules_follow_permissions() {
        let modules = visible_modules(&RoleKind::Librarian.permissions());
        assert!(modules.contains(&Module::Library));
        assert!(!modules.contains(&Module::Payroll));
    }
}

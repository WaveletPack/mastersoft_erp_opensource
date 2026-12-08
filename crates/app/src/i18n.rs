//! Minimal i18n layer. Catalogs cover navigation and shell strings; unknown
//! keys fall back to English so new screens are never blocked on translation.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    En,
    Hi,
    Ta,
    Ar,
}

impl Locale {
    pub const ALL: [Locale; 4] = [Locale::En, Locale::Hi, Locale::Ta, Locale::Ar];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Hi => "hi",
            Self::Ta => "ta",
            Self::Ar => "ar",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Hi => "हिन्दी",
            Self::Ta => "தமிழ்",
            Self::Ar => "العربية",
        }
    }

    pub fn direction(self) -> &'static str {
        if self == Self::Ar { "rtl" } else { "ltr" }
    }

    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|locale| locale.code() == code)
            .unwrap_or(Self::En)
    }
}

/// Translates a static key. Falls back to the English key itself.
pub fn t(locale: Locale, key: &'static str) -> &'static str {
    let translated = match (locale, key) {
        (Locale::Hi, "Dashboard") => Some("डैशबोर्ड"),
        (Locale::Hi, "Students") => Some("छात्र"),
        (Locale::Hi, "Fees") => Some("शुल्क"),
        (Locale::Hi, "Attendance") => Some("उपस्थिति"),
        (Locale::Hi, "Timetable") => Some("समय-सारणी"),
        (Locale::Hi, "Exams") => Some("परीक्षाएँ"),
        (Locale::Hi, "Results") => Some("परिणाम"),
        (Locale::Hi, "Admissions") => Some("प्रवेश"),
        (Locale::Hi, "Library") => Some("पुस्तकालय"),
        (Locale::Hi, "Hostel") => Some("छात्रावास"),
        (Locale::Hi, "Transport") => Some("परिवहन"),
        (Locale::Hi, "Events") => Some("कार्यक्रम"),
        (Locale::Hi, "Helpdesk") => Some("सहायता"),
        (Locale::Hi, "Inventory") => Some("भंडार"),
        (Locale::Hi, "LMS") => Some("शिक्षण"),
        (Locale::Hi, "Placement") => Some("नियोजन"),
        (Locale::Hi, "OBE") => Some("परिणाम आधारित शिक्षा"),
        (Locale::Hi, "Online exams") => Some("ऑनलाइन परीक्षा"),
        (Locale::Hi, "Accreditation") => Some("मान्यता"),
        (Locale::Hi, "HR") => Some("मानव संसाधन"),
        (Locale::Hi, "Users") => Some("उपयोगकर्ता"),
        (Locale::Hi, "Roles") => Some("भूमिकाएँ"),
        (Locale::Hi, "Reports") => Some("रिपोर्ट"),
        (Locale::Hi, "Audit log") => Some("लेखा परीक्षा"),
        (Locale::Hi, "Settings") => Some("सेटिंग्स"),
        (Locale::Hi, "Notifications") => Some("सूचनाएँ"),
        (Locale::Hi, "Sign in") => Some("साइन इन"),
        (Locale::Hi, "Sign out") => Some("साइन आउट"),

        (Locale::Ta, "Dashboard") => Some("டாஷ்போர்டு"),
        (Locale::Ta, "Students") => Some("மாணவர்கள்"),
        (Locale::Ta, "Fees") => Some("கட்டணங்கள்"),
        (Locale::Ta, "Attendance") => Some("வருகை"),
        (Locale::Ta, "Timetable") => Some("அட்டவணை"),
        (Locale::Ta, "Exams") => Some("தேர்வுகள்"),
        (Locale::Ta, "Results") => Some("முடிவுகள்"),
        (Locale::Ta, "Admissions") => Some("சேர்க்கை"),
        (Locale::Ta, "Library") => Some("நூலகம்"),
        (Locale::Ta, "Hostel") => Some("விடுதி"),
        (Locale::Ta, "Transport") => Some("போக்குவரத்து"),
        (Locale::Ta, "Events") => Some("நிகழ்வுகள்"),
        (Locale::Ta, "Helpdesk") => Some("உதவி மையம்"),
        (Locale::Ta, "Inventory") => Some("சரக்கு"),
        (Locale::Ta, "LMS") => Some("கற்றல்"),
        (Locale::Ta, "Placement") => Some("வேலைவாய்ப்பு"),
        (Locale::Ta, "OBE") => Some("விளைவு அடிப்படை கல்வி"),
        (Locale::Ta, "Online exams") => Some("ஆன்லைன் தேர்வுகள்"),
        (Locale::Ta, "Accreditation") => Some("அங்கீகாரம்"),
        (Locale::Ta, "HR") => Some("மனித வளம்"),
        (Locale::Ta, "Users") => Some("பயனர்கள்"),
        (Locale::Ta, "Roles") => Some("பங்குகள்"),
        (Locale::Ta, "Reports") => Some("அறிக்கைகள்"),
        (Locale::Ta, "Audit log") => Some("தணிக்கை பதிவு"),
        (Locale::Ta, "Settings") => Some("அமைப்புகள்"),
        (Locale::Ta, "Notifications") => Some("அறிவிப்புகள்"),
        (Locale::Ta, "Sign in") => Some("உள்நுழை"),
        (Locale::Ta, "Sign out") => Some("வெளியேறு"),

        (Locale::Ar, "Dashboard") => Some("لوحة التحكم"),
        (Locale::Ar, "Students") => Some("الطلاب"),
        (Locale::Ar, "Fees") => Some("الرسوم"),
        (Locale::Ar, "Attendance") => Some("الحضور"),
        (Locale::Ar, "Timetable") => Some("الجدول"),
        (Locale::Ar, "Exams") => Some("الامتحانات"),
        (Locale::Ar, "Results") => Some("النتائج"),
        (Locale::Ar, "Admissions") => Some("القبول"),
        (Locale::Ar, "Library") => Some("المكتبة"),
        (Locale::Ar, "Hostel") => Some("السكن"),
        (Locale::Ar, "Transport") => Some("النقل"),
        (Locale::Ar, "Events") => Some("الفعاليات"),
        (Locale::Ar, "Helpdesk") => Some("الدعم"),
        (Locale::Ar, "Inventory") => Some("المخزون"),
        (Locale::Ar, "LMS") => Some("التعلم"),
        (Locale::Ar, "Placement") => Some("التوظيف"),
        (Locale::Ar, "OBE") => Some("التعليم القائم على النتائج"),
        (Locale::Ar, "Online exams") => Some("الامتحانات عبر الإنترنت"),
        (Locale::Ar, "Accreditation") => Some("الاعتماد"),
        (Locale::Ar, "HR") => Some("الموارد البشرية"),
        (Locale::Ar, "Users") => Some("المستخدمون"),
        (Locale::Ar, "Roles") => Some("الأدوار"),
        (Locale::Ar, "Reports") => Some("التقارير"),
        (Locale::Ar, "Audit log") => Some("سجل التدقيق"),
        (Locale::Ar, "Settings") => Some("الإعدادات"),
        (Locale::Ar, "Notifications") => Some("الإشعارات"),
        (Locale::Ar, "Sign in") => Some("تسجيل الدخول"),
        (Locale::Ar, "Sign out") => Some("تسجيل الخروج"),
        _ => None,
    };
    translated.unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_translates_navigation() {
        for locale in Locale::ALL {
            assert!(!t(locale, "Dashboard").is_empty());
        }
        assert_eq!(t(Locale::En, "Dashboard"), "Dashboard");
        assert_ne!(t(Locale::Hi, "Dashboard"), "Dashboard");
    }

    #[test]
    fn unknown_keys_fall_back_to_english() {
        assert_eq!(t(Locale::Ar, "Some new label"), "Some new label");
    }

    #[test]
    fn arabic_is_rtl() {
        assert_eq!(Locale::Ar.direction(), "rtl");
        assert_eq!(Locale::En.direction(), "ltr");
        assert_eq!(Locale::from_code("ta"), Locale::Ta);
        assert_eq!(Locale::from_code("xx"), Locale::En);
    }
}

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
        // ---------------------------------------------------- shared UI keys
        (Locale::Hi, "Email") => Some("ईमेल"),
        (Locale::Hi, "Password") => Some("पासवर्ड"),
        (Locale::Hi, "Search") => Some("खोजें"),
        (Locale::Hi, "Jump to…") => Some("यहाँ जाएँ…"),
        (Locale::Hi, "Fees collected") => Some("शुल्क संग्रह"),
        (Locale::Hi, "Outstanding") => Some("बकाया"),
        (Locale::Hi, "Attendance today") => Some("आज की उपस्थिति"),
        (Locale::Hi, "At a glance") => Some("एक नज़र में"),
        (Locale::Hi, "Admission funnel") => Some("प्रवेश फ़नल"),
        (Locale::Hi, "Fee collection · last 6 months") => Some("शुल्क संग्रह · पिछले 6 महीने"),
        (Locale::Hi, "Attendance · last 14 days") => Some("उपस्थिति · पिछले 14 दिन"),
        (Locale::Hi, "Appearance") => Some("रूप"),
        (Locale::Hi, "Theme") => Some("थीम"),
        (Locale::Hi, "Density") => Some("घनत्व"),
        (Locale::Hi, "Language") => Some("भाषा"),
        (Locale::Hi, "Change password") => Some("पासवर्ड बदलें"),
        (Locale::Hi, "Current password") => Some("वर्तमान पासवर्ड"),
        (Locale::Hi, "New password") => Some("नया पासवर्ड"),
        (Locale::Hi, "Update password") => Some("पासवर्ड अपडेट करें"),
        (Locale::Hi, "Active sessions") => Some("सक्रिय सत्र"),

        (Locale::Ta, "Email") => Some("மின்னஞ்சல்"),
        (Locale::Ta, "Password") => Some("கடவுச்சொல்"),
        (Locale::Ta, "Search") => Some("தேடு"),
        (Locale::Ta, "Jump to…") => Some("இங்கே செல்…"),
        (Locale::Ta, "Fees collected") => Some("வசூலிக்கப்பட்ட கட்டணம்"),
        (Locale::Ta, "Outstanding") => Some("நிலுவை"),
        (Locale::Ta, "Attendance today") => Some("இன்றைய வருகை"),
        (Locale::Ta, "At a glance") => Some("ஒரு பார்வையில்"),
        (Locale::Ta, "Admission funnel") => Some("சேர்க்கை பாதை"),
        (Locale::Ta, "Fee collection · last 6 months") => Some("கட்டண வசூல் · கடந்த 6 மாதங்கள்"),
        (Locale::Ta, "Attendance · last 14 days") => Some("வருகை · கடந்த 14 நாட்கள்"),
        (Locale::Ta, "Appearance") => Some("தோற்றம்"),
        (Locale::Ta, "Theme") => Some("தீம்"),
        (Locale::Ta, "Density") => Some("அடர்த்தி"),
        (Locale::Ta, "Language") => Some("மொழி"),
        (Locale::Ta, "Change password") => Some("கடவுச்சொல்லை மாற்று"),
        (Locale::Ta, "Current password") => Some("தற்போதைய கடவுச்சொல்"),
        (Locale::Ta, "New password") => Some("புதிய கடவுச்சொல்"),
        (Locale::Ta, "Update password") => Some("கடவுச்சொல்லை புதுப்பி"),
        (Locale::Ta, "Active sessions") => Some("செயலில் உள்ள அமர்வுகள்"),

        (Locale::Ar, "Email") => Some("البريد الإلكتروني"),
        (Locale::Ar, "Password") => Some("كلمة المرور"),
        (Locale::Ar, "Search") => Some("بحث"),
        (Locale::Ar, "Jump to…") => Some("انتقل إلى…"),
        (Locale::Ar, "Fees collected") => Some("الرسوم المحصلة"),
        (Locale::Ar, "Outstanding") => Some("المستحقات"),
        (Locale::Ar, "Attendance today") => Some("حضور اليوم"),
        (Locale::Ar, "At a glance") => Some("نظرة سريعة"),
        (Locale::Ar, "Admission funnel") => Some("مسار القبول"),
        (Locale::Ar, "Fee collection · last 6 months") => Some("تحصيل الرسوم · آخر 6 أشهر"),
        (Locale::Ar, "Attendance · last 14 days") => Some("الحضور · آخر 14 يومًا"),
        (Locale::Ar, "Appearance") => Some("المظهر"),
        (Locale::Ar, "Theme") => Some("السمة"),
        (Locale::Ar, "Density") => Some("الكثافة"),
        (Locale::Ar, "Language") => Some("اللغة"),
        (Locale::Ar, "Change password") => Some("تغيير كلمة المرور"),
        (Locale::Ar, "Current password") => Some("كلمة المرور الحالية"),
        (Locale::Ar, "New password") => Some("كلمة المرور الجديدة"),
        (Locale::Ar, "Update password") => Some("تحديث كلمة المرور"),
        (Locale::Ar, "Active sessions") => Some("الجلسات النشطة"),

        (Locale::Hi, "Admission no") => Some("प्रवेश संख्या"),
        (Locale::Hi, "Student") => Some("छात्र"),
        (Locale::Hi, "Program") => Some("कार्यक्रम"),
        (Locale::Hi, "Section") => Some("अनुभाग"),
        (Locale::Hi, "Status") => Some("स्थिति"),
        (Locale::Hi, "New student") => Some("नया छात्र"),
        (Locale::Hi, "Previous") => Some("पिछला"),
        (Locale::Hi, "Next") => Some("अगला"),
        (Locale::Hi, "Search students…") => Some("छात्र खोजें…"),

        (Locale::Ta, "Admission no") => Some("சேர்க்கை எண்"),
        (Locale::Ta, "Student") => Some("மாணவர்"),
        (Locale::Ta, "Program") => Some("திட்டம்"),
        (Locale::Ta, "Section") => Some("பிரிவு"),
        (Locale::Ta, "Status") => Some("நிலை"),
        (Locale::Ta, "New student") => Some("புதிய மாணவர்"),
        (Locale::Ta, "Previous") => Some("முந்தைய"),
        (Locale::Ta, "Next") => Some("அடுத்து"),
        (Locale::Ta, "Search students…") => Some("மாணவர்களைத் தேடு…"),

        (Locale::Ar, "Admission no") => Some("رقم القبول"),
        (Locale::Ar, "Student") => Some("الطالب"),
        (Locale::Ar, "Program") => Some("البرنامج"),
        (Locale::Ar, "Section") => Some("القسم"),
        (Locale::Ar, "Status") => Some("الحالة"),
        (Locale::Ar, "New student") => Some("طالب جديد"),
        (Locale::Ar, "Previous") => Some("السابق"),
        (Locale::Ar, "Next") => Some("التالي"),
        (Locale::Ar, "Search students…") => Some("ابحث عن الطلاب…"),

        (Locale::Hi, "Invoices") => Some("चालान"),
        (Locale::Hi, "Payments") => Some("भुगतान"),
        (Locale::Hi, "Invoice") => Some("चालान"),
        (Locale::Hi, "Installment") => Some("किस्त"),
        (Locale::Hi, "Due") => Some("देय"),
        (Locale::Hi, "Total") => Some("कुल"),
        (Locale::Hi, "Balance") => Some("शेष"),
        (Locale::Hi, "Collect") => Some("संग्रह करें"),
        (Locale::Hi, "Pay online") => Some("ऑनलाइन भुगतान"),
        (Locale::Hi, "Dismiss") => Some("बंद करें"),
        (Locale::Hi, "Cancel") => Some("रद्द करें"),
        (Locale::Hi, "Record payment") => Some("भुगतान दर्ज करें"),
        (Locale::Hi, "Amount (paise)") => Some("राशि (पैसे)"),
        (Locale::Hi, "Method") => Some("विधि"),
        (Locale::Hi, "Reference") => Some("संदर्भ"),
        (Locale::Hi, "Billed") => Some("बिल"),
        (Locale::Hi, "Collected") => Some("संग्रहित"),
        (Locale::Hi, "Students with dues") => Some("बकाया वाले छात्र"),
        (Locale::Hi, "Receipt") => Some("रसीद"),

        (Locale::Ta, "Invoices") => Some("விலைப்பட்டியல்கள்"),
        (Locale::Ta, "Payments") => Some("பணம் செலுத்தல்கள்"),
        (Locale::Ta, "Invoice") => Some("விலைப்பட்டியல்"),
        (Locale::Ta, "Installment") => Some("தவணை"),
        (Locale::Ta, "Due") => Some("செலுத்த வேண்டியது"),
        (Locale::Ta, "Total") => Some("மொத்தம்"),
        (Locale::Ta, "Balance") => Some("இருப்பு"),
        (Locale::Ta, "Collect") => Some("வசூலி"),
        (Locale::Ta, "Pay online") => Some("ஆன்லைனில் செலுத்து"),
        (Locale::Ta, "Dismiss") => Some("மூடு"),
        (Locale::Ta, "Cancel") => Some("ரத்து"),
        (Locale::Ta, "Record payment") => Some("பணம் செலுத்தலைப் பதிவு"),
        (Locale::Ta, "Amount (paise)") => Some("தொகை (பைசா)"),
        (Locale::Ta, "Method") => Some("முறை"),
        (Locale::Ta, "Reference") => Some("குறிப்பு"),
        (Locale::Ta, "Billed") => Some("பில்"),
        (Locale::Ta, "Collected") => Some("வசூலிக்கப்பட்டது"),
        (Locale::Ta, "Students with dues") => Some("நிலுவை உள்ள மாணவர்கள்"),
        (Locale::Ta, "Receipt") => Some("ரசீது"),

        (Locale::Ar, "Invoices") => Some("الفواتير"),
        (Locale::Ar, "Payments") => Some("المدفوعات"),
        (Locale::Ar, "Invoice") => Some("فاتورة"),
        (Locale::Ar, "Installment") => Some("القسط"),
        (Locale::Ar, "Due") => Some("المستحق"),
        (Locale::Ar, "Total") => Some("الإجمالي"),
        (Locale::Ar, "Balance") => Some("الرصيد"),
        (Locale::Ar, "Collect") => Some("تحصيل"),
        (Locale::Ar, "Pay online") => Some("ادفع عبر الإنترنت"),
        (Locale::Ar, "Dismiss") => Some("تجاهل"),
        (Locale::Ar, "Cancel") => Some("إلغاء"),
        (Locale::Ar, "Record payment") => Some("تسجيل الدفع"),
        (Locale::Ar, "Amount (paise)") => Some("المبلغ (بيسة)"),
        (Locale::Ar, "Method") => Some("الطريقة"),
        (Locale::Ar, "Reference") => Some("المرجع"),
        (Locale::Ar, "Billed") => Some("المفوتر"),
        (Locale::Ar, "Collected") => Some("المحصل"),
        (Locale::Ar, "Students with dues") => Some("الطلاب عليهم مستحقات"),
        (Locale::Ar, "Receipt") => Some("إيصال"),

        (Locale::Hi, "Mark") => Some("चिह्न"),
        (Locale::Ta, "Mark") => Some("குறி"),
        (Locale::Ar, "Mark") => Some("علامة"),

        (Locale::Hi, "Marks") => Some("अंक"),
        (Locale::Ta, "Marks") => Some("மதிப்பெண்கள்"),
        (Locale::Ar, "Marks") => Some("الدرجات"),

        (Locale::Hi, "Max") => Some("अधिकतम"),
        (Locale::Ta, "Max") => Some("அதிகபட்சம்"),
        (Locale::Ar, "Max") => Some("الحد الأقصى"),

        (Locale::Hi, "Saved") => Some("सहेजा गया"),
        (Locale::Ta, "Saved") => Some("சேமிக்கப்பட்டது"),
        (Locale::Ar, "Saved") => Some("تم الحفظ"),

        (Locale::Hi, "Save attendance") => Some("उपस्थिति सहेजें"),
        (Locale::Ta, "Save attendance") => Some("வருகையைச் சேமி"),
        (Locale::Ar, "Save attendance") => Some("حفظ الحضور"),

        (Locale::Hi, "Select a session") => Some("सत्र चुनें"),
        (Locale::Ta, "Select a session") => Some("அமர்வைத் தேர்ந்தெடு"),
        (Locale::Ar, "Select a session") => Some("اختر جلسة"),

        (Locale::Hi, "Choose a class session to mark attendance.") => {
            Some("उपस्थिति दर्ज करने के लिए कक्षा सत्र चुनें।")
        }
        (Locale::Ta, "Choose a class session to mark attendance.") => {
            Some("வருகையைப் பதிவு செய்ய ஒரு வகுப்பு அமர்வைத் தேர்ந்தெடுக்கவும்.")
        }
        (Locale::Ar, "Choose a class session to mark attendance.") => {
            Some("اختر جلسة صفية لتسجيل الحضور.")
        }

        (Locale::Hi, "Save marks") => Some("अंक सहेजें"),
        (Locale::Ta, "Save marks") => Some("மதிப்பெண்களைச் சேமி"),
        (Locale::Ar, "Save marks") => Some("حفظ الدرجات"),

        (Locale::Hi, "Select an exam") => Some("परीक्षा चुनें"),
        (Locale::Ta, "Select an exam") => Some("தேர்வைத் தேர்ந்தெடு"),
        (Locale::Ar, "Select an exam") => Some("اختر امتحانًا"),

        (Locale::Hi, "Choose an exam event to enter marks.") => Some("अंक दर्ज करने के लिए परीक्षा चुनें।"),
        (Locale::Ta, "Choose an exam event to enter marks.") => {
            Some("மதிப்பெண்களை உள்ளிட ஒரு தேர்வைத் தேர்ந்தெடுக்கவும்.")
        }
        (Locale::Ar, "Choose an exam event to enter marks.") => Some("اختر امتحانًا لإدخال الدرجات."),

        (Locale::Hi, "Publish approved") => Some("स्वीकृत प्रकाशित करें"),
        (Locale::Ta, "Publish approved") => Some("அங்கீகரிக்கப்பட்டதை வெளியிடு"),
        (Locale::Ar, "Publish approved") => Some("نشر المعتمد"),

        (Locale::Hi, "Term") => Some("सेमेस्टर"),
        (Locale::Ta, "Term") => Some("பருவம்"),
        (Locale::Ar, "Term") => Some("الفصل الدراسي"),

        (Locale::Hi, "SGPA") => Some("एसजीपीए"),
        (Locale::Ta, "SGPA") => Some("எஸ்ஜிபிஏ"),
        (Locale::Ar, "SGPA") => Some("المعدل الفصلي"),

        (Locale::Hi, "CGPA") => Some("सीजीपीए"),
        (Locale::Ta, "CGPA") => Some("சிஜிபிஏ"),
        (Locale::Ar, "CGPA") => Some("المعدل التراكمي"),

        (Locale::Hi, "Marksheet") => Some("अंकतालिका"),
        (Locale::Ta, "Marksheet") => Some("மதிப்பெண் சீட்டு"),
        (Locale::Ar, "Marksheet") => Some("كشف الدرجات"),

        (Locale::Hi, "Download marksheet") => Some("अंकतालिका डाउनलोड करें"),
        (Locale::Ta, "Download marksheet") => Some("மதிப்பெண் சீட்டைப் பதிவிறக்கு"),
        (Locale::Ar, "Download marksheet") => Some("تنزيل كشف الدرجات"),

        (Locale::Hi, "Add class") => Some("कक्षा जोड़ें"),
        (Locale::Ta, "Add class") => Some("வகுப்பைச் சேர்"),
        (Locale::Ar, "Add class") => Some("إضافة حصة"),

        (Locale::Hi, "Subject") => Some("विषय"),
        (Locale::Ta, "Subject") => Some("பாடம்"),
        (Locale::Ar, "Subject") => Some("المادة"),

        (Locale::Hi, "Faculty") => Some("शिक्षक"),
        (Locale::Ta, "Faculty") => Some("ஆசிரியர்"),
        (Locale::Ar, "Faculty") => Some("عضو هيئة التدريس"),

        (Locale::Hi, "Weekday") => Some("कार्यदिवस"),
        (Locale::Ta, "Weekday") => Some("வாரநாள்"),
        (Locale::Ar, "Weekday") => Some("يوم الأسبوع"),

        (Locale::Hi, "Start") => Some("प्रारंभ"),
        (Locale::Ta, "Start") => Some("தொடக்கம்"),
        (Locale::Ar, "Start") => Some("البداية"),

        (Locale::Hi, "End") => Some("समाप्त"),
        (Locale::Ta, "End") => Some("முடிவு"),
        (Locale::Ar, "End") => Some("النهاية"),

        (Locale::Hi, "Add to timetable") => Some("समय-सारणी में जोड़ें"),
        (Locale::Ta, "Add to timetable") => Some("நேர அட்டவணையில் சேர்"),
        (Locale::Ar, "Add to timetable") => Some("أضف إلى الجدول"),

        (Locale::Hi, "Day") => Some("दिन"),
        (Locale::Ta, "Day") => Some("நாள்"),
        (Locale::Ar, "Day") => Some("اليوم"),

        (Locale::Hi, "Time") => Some("समय"),
        (Locale::Ta, "Time") => Some("நேரம்"),
        (Locale::Ar, "Time") => Some("الوقت"),

        (Locale::Hi, "Room") => Some("कक्ष"),
        (Locale::Ta, "Room") => Some("அறை"),
        (Locale::Ar, "Room") => Some("القاعة"),

        (Locale::Hi, "Remove") => Some("हटाएँ"),
        (Locale::Ta, "Remove") => Some("நீக்கு"),
        (Locale::Ar, "Remove") => Some("إزالة"),

        (Locale::Hi, "Application") => Some("आवेदन"),
        (Locale::Ta, "Application") => Some("விண்ணப்பம்"),
        (Locale::Ar, "Application") => Some("الطلب"),

        (Locale::Hi, "Applicant") => Some("आवेदक"),
        (Locale::Ta, "Applicant") => Some("விண்ணப்பதாரர்"),
        (Locale::Ar, "Applicant") => Some("المتقدم"),

        (Locale::Hi, "Category") => Some("श्रेणी"),
        (Locale::Ta, "Category") => Some("வகை"),
        (Locale::Ar, "Category") => Some("الفئة"),

        (Locale::Hi, "Merit") => Some("मेरिट"),
        (Locale::Ta, "Merit") => Some("தகுதி"),
        (Locale::Ar, "Merit") => Some("الجدارة"),

        (Locale::Hi, "Rank") => Some("रैंक"),
        (Locale::Ta, "Rank") => Some("தரவரிசை"),
        (Locale::Ar, "Rank") => Some("الترتيب"),

        (Locale::Hi, "Generate merit list") => Some("मेरिट सूची बनाएँ"),
        (Locale::Ta, "Generate merit list") => Some("தகுதிப் பட்டியலை உருவாக்கு"),
        (Locale::Ar, "Generate merit list") => Some("إنشاء قائمة الجدارة"),

        (Locale::Hi, "Admit") => Some("प्रवेश दें"),
        (Locale::Ta, "Admit") => Some("சேர்"),
        (Locale::Ar, "Admit") => Some("قبول"),

        (Locale::Hi, "Offer") => Some("प्रस्ताव"),
        (Locale::Ta, "Offer") => Some("சலுகை"),
        (Locale::Ar, "Offer") => Some("عرض"),

        (Locale::Hi, "Report builder") => Some("रिपोर्ट बिल्डर"),
        (Locale::Ta, "Report builder") => Some("அறிக்கை உருவாக்கி"),
        (Locale::Ar, "Report builder") => Some("منشئ التقارير"),

        (Locale::Hi, "Module") => Some("मॉड्यूल"),
        (Locale::Ta, "Module") => Some("தொகுதி"),
        (Locale::Ar, "Module") => Some("الوحدة"),

        (Locale::Hi, "Filter text") => Some("फ़िल्टर पाठ"),
        (Locale::Ta, "Filter text") => Some("வடிகட்டி உரை"),
        (Locale::Ar, "Filter text") => Some("نص التصفية"),

        (Locale::Hi, "Save as") => Some("इस रूप में सहेजें"),
        (Locale::Ta, "Save as") => Some("இவ்வாறு சேமி"),
        (Locale::Ar, "Save as") => Some("حفظ باسم"),

        (Locale::Hi, "Run CSV") => Some("CSV चलाएँ"),
        (Locale::Ta, "Run CSV") => Some("CSV இயக்கு"),
        (Locale::Ar, "Run CSV") => Some("تشغيل CSV"),

        (Locale::Hi, "Run XLSX") => Some("XLSX चलाएँ"),
        (Locale::Ta, "Run XLSX") => Some("XLSX இயக்கு"),
        (Locale::Ar, "Run XLSX") => Some("تشغيل XLSX"),

        (Locale::Hi, "Run PDF") => Some("PDF चलाएँ"),
        (Locale::Ta, "Run PDF") => Some("PDF இயக்கு"),
        (Locale::Ar, "Run PDF") => Some("تشغيل PDF"),

        (Locale::Hi, "Run") => Some("चलाएँ"),
        (Locale::Ta, "Run") => Some("இயக்கு"),
        (Locale::Ar, "Run") => Some("تشغيل"),

        (Locale::Hi, "Save report") => Some("रिपोर्ट सहेजें"),
        (Locale::Ta, "Save report") => Some("அறிக்கையைச் சேமி"),
        (Locale::Ar, "Save report") => Some("حفظ التقرير"),

        (Locale::Hi, "Report") => Some("रिपोर्ट"),
        (Locale::Ta, "Report") => Some("அறிக்கை"),
        (Locale::Ar, "Report") => Some("تقرير"),

        (Locale::Hi, "Filters") => Some("फ़िल्टर"),
        (Locale::Ta, "Filters") => Some("வடிகட்டிகள்"),
        (Locale::Ar, "Filters") => Some("عوامل التصفية"),

        (Locale::Hi, "Issue to member") => Some("सदस्य को जारी करें"),
        (Locale::Ta, "Issue to member") => Some("உறுப்பினருக்கு வழங்கு"),
        (Locale::Ar, "Issue to member") => Some("إعارة إلى عضو"),

        (Locale::Hi, "Catalog") => Some("सूची"),
        (Locale::Ta, "Catalog") => Some("பட்டியல்"),
        (Locale::Ar, "Catalog") => Some("الفهرس"),

        (Locale::Hi, "Loans") => Some("ऋण"),
        (Locale::Ta, "Loans") => Some("கடன்கள்"),
        (Locale::Ar, "Loans") => Some("الإعارات"),

        (Locale::Hi, "Title") => Some("शीर्षक"),
        (Locale::Ta, "Title") => Some("தலைப்பு"),
        (Locale::Ar, "Title") => Some("العنوان"),

        (Locale::Hi, "Author") => Some("लेखक"),
        (Locale::Ta, "Author") => Some("ஆசிரியர்"),
        (Locale::Ar, "Author") => Some("المؤلف"),

        (Locale::Hi, "ISBN") => Some("आईएसबीएन"),
        (Locale::Ta, "ISBN") => Some("ISBN"),
        (Locale::Ar, "ISBN") => Some("ردمك"),

        (Locale::Hi, "Available") => Some("उपलब्ध"),
        (Locale::Ta, "Available") => Some("கிடைக்கும்"),
        (Locale::Ar, "Available") => Some("المتاح"),

        (Locale::Hi, "Book") => Some("पुस्तक"),
        (Locale::Ta, "Book") => Some("புத்தகம்"),
        (Locale::Ar, "Book") => Some("كتاب"),

        (Locale::Hi, "Member") => Some("सदस्य"),
        (Locale::Ta, "Member") => Some("உறுப்பினர்"),
        (Locale::Ar, "Member") => Some("عضو"),

        (Locale::Hi, "Issued") => Some("जारी"),
        (Locale::Ta, "Issued") => Some("வழங்கப்பட்டது"),
        (Locale::Ar, "Issued") => Some("صادر"),

        (Locale::Hi, "Fine") => Some("जुर्माना"),
        (Locale::Ta, "Fine") => Some("அபராதம்"),
        (Locale::Ar, "Fine") => Some("غرامة"),

        (Locale::Hi, "Issue") => Some("जारी करें"),
        (Locale::Ta, "Issue") => Some("வழங்கு"),
        (Locale::Ar, "Issue") => Some("إعارة"),

        (Locale::Hi, "Return") => Some("वापस करें"),
        (Locale::Ta, "Return") => Some("திருப்பி அளி"),
        (Locale::Ar, "Return") => Some("إرجاع"),

        (Locale::Hi, "Beds") => Some("बेड"),
        (Locale::Ta, "Beds") => Some("படுக்கைகள்"),
        (Locale::Ar, "Beds") => Some("الأسرّة"),

        (Locale::Hi, "Active allotments") => Some("सक्रिय आवंटन"),
        (Locale::Ta, "Active allotments") => Some("செயலில் உள்ள ஒதுக்கீடுகள்"),
        (Locale::Ar, "Active allotments") => Some("التخصيصات النشطة"),

        (Locale::Hi, "Visitor log") => Some("आगंतुक लॉग"),
        (Locale::Ta, "Visitor log") => Some("பார்வையாளர் பதிவு"),
        (Locale::Ar, "Visitor log") => Some("سجل الزوار"),

        (Locale::Hi, "Visitor") => Some("आगंतुक"),
        (Locale::Ta, "Visitor") => Some("பார்வையாளர்"),
        (Locale::Ar, "Visitor") => Some("الزائر"),

        (Locale::Hi, "Relation") => Some("संबंध"),
        (Locale::Ta, "Relation") => Some("உறவு"),
        (Locale::Ar, "Relation") => Some("العلاقة"),

        (Locale::Hi, "Purpose") => Some("उद्देश्य"),
        (Locale::Ta, "Purpose") => Some("நோக்கம்"),
        (Locale::Ar, "Purpose") => Some("الغرض"),

        (Locale::Hi, "Bed") => Some("बेड"),
        (Locale::Ta, "Bed") => Some("படுக்கை"),
        (Locale::Ar, "Bed") => Some("سرير"),

        (Locale::Hi, "Occupant") => Some("निवासी"),
        (Locale::Ta, "Occupant") => Some("தங்கியிருப்பவர்"),
        (Locale::Ar, "Occupant") => Some("الشاغل"),

        (Locale::Hi, "Since") => Some("से"),
        (Locale::Ta, "Since") => Some("முதல்"),
        (Locale::Ar, "Since") => Some("منذ"),

        (Locale::Hi, "In") => Some("आगमन"),
        (Locale::Ta, "In") => Some("உள்ளே"),
        (Locale::Ar, "In") => Some("دخول"),

        (Locale::Hi, "Out") => Some("प्रस्थान"),
        (Locale::Ta, "Out") => Some("வெளியே"),
        (Locale::Ar, "Out") => Some("خروج"),

        (Locale::Hi, "Allot to") => Some("आवंटित करें"),
        (Locale::Ta, "Allot to") => Some("ஒதுக்கு"),
        (Locale::Ar, "Allot to") => Some("تخصيص إلى"),

        (Locale::Hi, "Allot") => Some("आवंटित करें"),
        (Locale::Ta, "Allot") => Some("ஒதுக்கு"),
        (Locale::Ar, "Allot") => Some("تخصيص"),

        (Locale::Hi, "Vacate") => Some("खाली करें"),
        (Locale::Ta, "Vacate") => Some("காலி செய்"),
        (Locale::Ar, "Vacate") => Some("إخلاء"),

        (Locale::Hi, "Log visitor") => Some("आगंतुक दर्ज करें"),
        (Locale::Ta, "Log visitor") => Some("பார்வையாளரைப் பதிவு"),
        (Locale::Ar, "Log visitor") => Some("تسجيل زائر"),

        (Locale::Hi, "Allocate student") => Some("छात्र आवंटित करें"),
        (Locale::Ta, "Allocate student") => Some("மாணவரை ஒதுக்கு"),
        (Locale::Ar, "Allocate student") => Some("تخصيص طالب"),

        (Locale::Hi, "Active allocations") => Some("सक्रिय आवंटन"),
        (Locale::Ta, "Active allocations") => Some("செயலில் உள்ள ஒதுக்கீடுகள்"),
        (Locale::Ar, "Active allocations") => Some("التخصيصات النشطة"),

        (Locale::Hi, "Stop") => Some("स्टॉप"),
        (Locale::Ta, "Stop") => Some("நிறுத்தம்"),
        (Locale::Ar, "Stop") => Some("المحطة"),

        (Locale::Hi, "Route") => Some("मार्ग"),
        (Locale::Ta, "Route") => Some("வழித்தடம்"),
        (Locale::Ar, "Route") => Some("المسار"),

        (Locale::Hi, "Allocate") => Some("आवंटित करें"),
        (Locale::Ta, "Allocate") => Some("ஒதுக்கு"),
        (Locale::Ar, "Allocate") => Some("تخصيص"),

        (Locale::Hi, "Payroll") => Some("वेतन"),
        (Locale::Ta, "Payroll") => Some("ஊதியம்"),
        (Locale::Ar, "Payroll") => Some("الرواتب"),

        (Locale::Hi, "New payroll run") => Some("नई वेतन प्रक्रिया"),
        (Locale::Ta, "New payroll run") => Some("புதிய ஊதிய இயக்கம்"),
        (Locale::Ar, "New payroll run") => Some("دورة رواتب جديدة"),

        (Locale::Hi, "Period start") => Some("अवधि प्रारंभ"),
        (Locale::Ta, "Period start") => Some("காலத் தொடக்கம்"),
        (Locale::Ar, "Period start") => Some("بداية الفترة"),

        (Locale::Hi, "Period end") => Some("अवधि समाप्त"),
        (Locale::Ta, "Period end") => Some("கால முடிவு"),
        (Locale::Ar, "Period end") => Some("نهاية الفترة"),

        (Locale::Hi, "Pay date") => Some("भुगतान तिथि"),
        (Locale::Ta, "Pay date") => Some("செலுத்தும் தேதி"),
        (Locale::Ar, "Pay date") => Some("تاريخ الدفع"),

        (Locale::Hi, "Process payroll") => Some("वेतन संसाधित करें"),
        (Locale::Ta, "Process payroll") => Some("ஊதியத்தைச் செயலாக்கு"),
        (Locale::Ar, "Process payroll") => Some("معالجة الرواتب"),

        (Locale::Hi, "Payslips") => Some("वेतन पर्चियाँ"),
        (Locale::Ta, "Payslips") => Some("ஊதிய சீட்டுகள்"),
        (Locale::Ar, "Payslips") => Some("قسائم الرواتب"),

        (Locale::Hi, "Approve") => Some("स्वीकृत करें"),
        (Locale::Ta, "Approve") => Some("அங்கீகரி"),
        (Locale::Ar, "Approve") => Some("اعتماد"),

        (Locale::Hi, "Mark paid") => Some("भुगतान चिह्नित करें"),
        (Locale::Ta, "Mark paid") => Some("செலுத்தியதாகக் குறி"),
        (Locale::Ar, "Mark paid") => Some("وضع علامة مدفوع"),

        (Locale::Hi, "Staff") => Some("कर्मचारी"),
        (Locale::Ta, "Staff") => Some("பணியாளர்கள்"),
        (Locale::Ar, "Staff") => Some("الموظفون"),

        (Locale::Hi, "Employee") => Some("कर्मचारी"),
        (Locale::Ta, "Employee") => Some("பணியாளர்"),
        (Locale::Ar, "Employee") => Some("الموظف"),

        (Locale::Hi, "Gross") => Some("सकल"),
        (Locale::Ta, "Gross") => Some("மொத்தம்"),
        (Locale::Ar, "Gross") => Some("الإجمالي"),

        (Locale::Hi, "Deductions") => Some("कटौतियाँ"),
        (Locale::Ta, "Deductions") => Some("பிடித்தங்கள்"),
        (Locale::Ar, "Deductions") => Some("الاستقطاعات"),

        (Locale::Hi, "Net") => Some("शुद्ध"),
        (Locale::Ta, "Net") => Some("நிகரம்"),
        (Locale::Ar, "Net") => Some("الصافي"),

        (Locale::Hi, "Resolve") => Some("हल करें"),
        (Locale::Ta, "Resolve") => Some("தீர்"),
        (Locale::Ar, "Resolve") => Some("حل"),

        (Locale::Hi, "Assign") => Some("सौंपें"),
        (Locale::Ta, "Assign") => Some("ஒதுக்கு"),
        (Locale::Ar, "Assign") => Some("تعيين"),

        (Locale::Hi, "Write a reply…") => Some("उत्तर लिखें…"),
        (Locale::Ta, "Write a reply…") => Some("பதிலை எழுது…"),
        (Locale::Ar, "Write a reply…") => Some("اكتب ردًا…"),

        (Locale::Hi, "Send") => Some("भेजें"),
        (Locale::Ta, "Send") => Some("அனுப்பு"),
        (Locale::Ar, "Send") => Some("إرسال"),

        (Locale::Hi, "Applications") => Some("आवेदन"),
        (Locale::Ta, "Applications") => Some("விண்ணப்பங்கள்"),
        (Locale::Ar, "Applications") => Some("الطلبات"),

        (Locale::Hi, "Round") => Some("दौर"),
        (Locale::Ta, "Round") => Some("சுற்று"),
        (Locale::Ar, "Round") => Some("الجولة"),

        (Locale::Hi, "Shortlist") => Some("शॉर्टलिस्ट"),
        (Locale::Ta, "Shortlist") => Some("பட்டியலிடு"),
        (Locale::Ar, "Shortlist") => Some("القائمة المختصرة"),

        (Locale::Hi, "Interview") => Some("साक्षात्कार"),
        (Locale::Ta, "Interview") => Some("நேர்காணல்"),
        (Locale::Ar, "Interview") => Some("المقابلة"),

        (Locale::Hi, "Reject") => Some("अस्वीकार"),
        (Locale::Ta, "Reject") => Some("நிராகரி"),
        (Locale::Ar, "Reject") => Some("رفض"),

        (Locale::Hi, "Add data point") => Some("डेटा बिंदु जोड़ें"),
        (Locale::Ta, "Add data point") => Some("தரவு புள்ளியைச் சேர்"),
        (Locale::Ar, "Add data point") => Some("إضافة نقطة بيانات"),

        (Locale::Hi, "Metric") => Some("मापदंड"),
        (Locale::Ta, "Metric") => Some("அளவீடு"),
        (Locale::Ar, "Metric") => Some("المؤشر"),

        (Locale::Hi, "Academic year") => Some("शैक्षणिक वर्ष"),
        (Locale::Ta, "Academic year") => Some("கல்வி ஆண்டு"),
        (Locale::Ar, "Academic year") => Some("العام الدراسي"),

        (Locale::Hi, "Value (JSON)") => Some("मान (JSON)"),
        (Locale::Ta, "Value (JSON)") => Some("மதிப்பு (JSON)"),
        (Locale::Ar, "Value (JSON)") => Some("القيمة (JSON)"),

        (Locale::Hi, "Year") => Some("वर्ष"),
        (Locale::Ta, "Year") => Some("ஆண்டு"),
        (Locale::Ar, "Year") => Some("السنة"),

        (Locale::Hi, "Value") => Some("मान"),
        (Locale::Ta, "Value") => Some("மதிப்பு"),
        (Locale::Ar, "Value") => Some("القيمة"),

        (Locale::Hi, "Verified") => Some("सत्यापित"),
        (Locale::Ta, "Verified") => Some("சரிபார்க்கப்பட்டது"),
        (Locale::Ar, "Verified") => Some("تم التحقق"),

        (Locale::Hi, "Collected data") => Some("एकत्रित डेटा"),
        (Locale::Ta, "Collected data") => Some("சேகரிக்கப்பட்ட தரவு"),
        (Locale::Ar, "Collected data") => Some("البيانات المجمعة"),

        (Locale::Hi, "Save") => Some("सहेजें"),
        (Locale::Ta, "Save") => Some("சேமி"),
        (Locale::Ar, "Save") => Some("حفظ"),

        (Locale::Hi, "Context") => Some("संदर्भ"),
        (Locale::Ta, "Context") => Some("சூழல்"),
        (Locale::Ar, "Context") => Some("السياق"),

        (Locale::Hi, "CO → PO mapping (click to cycle level 0-3)") => {
            Some("CO → PO मैपिंग (स्तर 0-3 के लिए क्लिक करें)")
        }
        (Locale::Ta, "CO → PO mapping (click to cycle level 0-3)") => {
            Some("CO → PO மேப்பிங் (நிலை 0-3 மாற மிகவும்)")
        }
        (Locale::Ar, "CO → PO mapping (click to cycle level 0-3)") => {
            Some("ربط CO → PO (انقر للتبديل بين المستويات 0-3)")
        }

        (Locale::Hi, "CO") => Some("सीओ"),
        (Locale::Ta, "CO") => Some("CO"),
        (Locale::Ar, "CO") => Some("CO"),

        (Locale::Hi, "Attainment %") => Some("प्राप्ति %"),
        (Locale::Ta, "Attainment %") => Some("அடைவு %"),
        (Locale::Ar, "Attainment %") => Some("نسبة التحقق %"),

        (Locale::Hi, "Outcome-based education") => Some("परिणाम आधारित शिक्षा"),
        (Locale::Ta, "Outcome-based education") => Some("விளைவு அடிப்படையிலான கல்வி"),
        (Locale::Ar, "Outcome-based education") => Some("التعليم القائم على النتائج"),

        (Locale::Hi, "No active attempt") => Some("कोई सक्रिय प्रयास नहीं"),
        (Locale::Ta, "No active attempt") => Some("செயலில் உள்ள முயற்சி இல்லை"),
        (Locale::Ar, "No active attempt") => Some("لا توجد محاولة نشطة"),

        (Locale::Hi, "Pick an exam below to start.") => Some("शुरू करने के लिए नीचे परीक्षा चुनें।"),
        (Locale::Ta, "Pick an exam below to start.") => Some("தொடங்க கீழே ஒரு தேர்வைத் தேர்ந்தெடுக்கவும்."),
        (Locale::Ar, "Pick an exam below to start.") => Some("اختر امتحانًا أدناه للبدء."),

        (Locale::Hi, "Question") => Some("प्रश्न"),
        (Locale::Ta, "Question") => Some("கேள்வி"),
        (Locale::Ar, "Question") => Some("السؤال"),

        (Locale::Hi, "Options (comma separated)") => Some("विकल्प (कॉमा से अलग)"),
        (Locale::Ta, "Options (comma separated)") => Some("விருப்பங்கள் (காற்புள்ளியால் பிரிக்கப்பட்டது)"),
        (Locale::Ar, "Options (comma separated)") => Some("الخيارات (مفصولة بفواصل)"),

        (Locale::Hi, "Correct option indexes") => Some("सही विकल्प सूचकांक"),
        (Locale::Ta, "Correct option indexes") => Some("சரியான விருப்பக் குறியீடுகள்"),
        (Locale::Ar, "Correct option indexes") => Some("فهارس الخيارات الصحيحة"),

        (Locale::Hi, "Kind") => Some("प्रकार"),
        (Locale::Ta, "Kind") => Some("வகை"),
        (Locale::Ar, "Kind") => Some("النوع"),

        (Locale::Hi, "Answer") => Some("उत्तर"),
        (Locale::Ta, "Answer") => Some("பதில்"),
        (Locale::Ar, "Answer") => Some("الإجابة"),

        (Locale::Hi, "Submit exam") => Some("परीक्षा जमा करें"),
        (Locale::Ta, "Submit exam") => Some("தேர்வைச் சமர்ப்பி"),
        (Locale::Ar, "Submit exam") => Some("تسليم الامتحان"),

        (Locale::Hi, "Single choice") => Some("एकल चयन"),
        (Locale::Ta, "Single choice") => Some("ஒற்றைத் தேர்வு"),
        (Locale::Ar, "Single choice") => Some("اختيار واحد"),

        (Locale::Hi, "Multiple choice") => Some("बहुविकल्पीय"),
        (Locale::Ta, "Multiple choice") => Some("பல தேர்வு"),
        (Locale::Ar, "Multiple choice") => Some("اختيار متعدد"),

        (Locale::Hi, "User") => Some("उपयोगकर्ता"),
        (Locale::Ta, "User") => Some("பயனர்"),
        (Locale::Ar, "User") => Some("المستخدم"),

        (Locale::Hi, "Last login") => Some("अंतिम लॉगिन"),
        (Locale::Ta, "Last login") => Some("கடைசி உள்நுழைவு"),
        (Locale::Ar, "Last login") => Some("آخر تسجيل دخول"),

        (Locale::Hi, "Invite user") => Some("उपयोगकर्ता आमंत्रित करें"),
        (Locale::Ta, "Invite user") => Some("பயனரை அழை"),
        (Locale::Ar, "Invite user") => Some("دعوة مستخدم"),

        (Locale::Hi, "Search name or email…") => Some("नाम या ईमेल खोजें…"),
        (Locale::Ta, "Search name or email…") => Some("பெயர் அல்லது மின்னஞ்சலைத் தேடு…"),
        (Locale::Ar, "Search name or email…") => Some("ابحث بالاسم أو البريد الإلكتروني…"),

        (Locale::Hi, "Roles & permissions") => Some("भूमिकाएँ और अनुमतियाँ"),
        (Locale::Ta, "Roles & permissions") => Some("பாத்திரங்கள் மற்றும் அனுமதிகள்"),
        (Locale::Ar, "Roles & permissions") => Some("الأدوار والصلاحيات"),

        (Locale::Hi, "Select a role") => Some("भूमिका चुनें"),
        (Locale::Ta, "Select a role") => Some("பாத்திரத்தைத் தேர்ந்தெடு"),
        (Locale::Ar, "Select a role") => Some("اختر دورًا"),

        (Locale::Hi, "Choose a role on the left to review its grants.") => {
            Some("अनुमतियों की समीक्षा के लिए बाईं ओर भूमिका चुनें।")
        }
        (Locale::Ta, "Choose a role on the left to review its grants.") => {
            Some("அனுமதிகளைப் பார்க்க இடதுபுறம் ஒரு பாத்திரத்தைத் தேர்ந்தெடுக்கவும்.")
        }
        (Locale::Ar, "Choose a role on the left to review its grants.") => {
            Some("اختر دورًا من اليسار لمراجعة صلاحياته.")
        }

        (Locale::Hi, "Permissions") => Some("अनुमतियाँ"),
        (Locale::Ta, "Permissions") => Some("அனுமதிகள்"),
        (Locale::Ar, "Permissions") => Some("الصلاحيات"),

        (Locale::Hi, "Save permissions") => Some("अनुमतियाँ सहेजें"),
        (Locale::Ta, "Save permissions") => Some("அனுமதிகளைச் சேமி"),
        (Locale::Ar, "Save permissions") => Some("حفظ الصلاحيات"),

        (Locale::Hi, "Inbox zero") => Some("इनबॉक्स शून्य"),
        (Locale::Ta, "Inbox zero") => Some("இன்பாக்ஸ் காலி"),
        (Locale::Ar, "Inbox zero") => Some("صندوق الوارد فارغ"),

        (Locale::Hi, "When") => Some("कब"),
        (Locale::Ta, "When") => Some("எப்போது"),
        (Locale::Ar, "When") => Some("متى"),

        (Locale::Hi, "Actor") => Some("कर्ता"),
        (Locale::Ta, "Actor") => Some("செயல்படுத்தியவர்"),
        (Locale::Ar, "Actor") => Some("المنفذ"),

        (Locale::Hi, "Action") => Some("क्रिया"),
        (Locale::Ta, "Action") => Some("செயல்"),
        (Locale::Ar, "Action") => Some("الإجراء"),

        (Locale::Hi, "Entity") => Some("इकाई"),
        (Locale::Ta, "Entity") => Some("பொருள்"),
        (Locale::Ar, "Entity") => Some("الكيان"),

        (Locale::Hi, "Entity id") => Some("इकाई आईडी"),
        (Locale::Ta, "Entity id") => Some("பொருள் ஐடி"),
        (Locale::Ar, "Entity id") => Some("معرف الكيان"),

        (Locale::Hi, "IP") => Some("आईपी"),
        (Locale::Ta, "IP") => Some("IP"),
        (Locale::Ar, "IP") => Some("IP"),

        (Locale::Hi, "Two-factor authentication") => Some("दो-चरणीय प्रमाणीकरण"),
        (Locale::Ta, "Two-factor authentication") => Some("இரு படி அங்கீகாரம்"),
        (Locale::Ar, "Two-factor authentication") => Some("المصادقة الثنائية"),

        (Locale::Hi, "Enabled") => Some("सक्षम"),
        (Locale::Ta, "Enabled") => Some("இயக்கப்பட்டது"),
        (Locale::Ar, "Enabled") => Some("ممكّن"),

        (Locale::Hi, "Disable 2FA") => Some("2FA बंद करें"),
        (Locale::Ta, "Disable 2FA") => Some("2FA ஐ முடக்கு"),
        (Locale::Ar, "Disable 2FA") => Some("تعطيل 2FA"),

        (Locale::Hi, "Enable 2FA") => Some("2FA चालू करें"),
        (Locale::Ta, "Enable 2FA") => Some("2FA ஐ இயக்கு"),
        (Locale::Ar, "Enable 2FA") => Some("تفعيل 2FA"),

        (Locale::Hi, "Set up 2FA") => Some("2FA सेट करें"),
        (Locale::Ta, "Set up 2FA") => Some("2FA அமை"),
        (Locale::Ar, "Set up 2FA") => Some("إعداد 2FA"),

        (Locale::Hi, "Revoke") => Some("निरस्त करें"),
        (Locale::Ta, "Revoke") => Some("ரத்து செய்"),
        (Locale::Ar, "Revoke") => Some("إبطال"),

        (Locale::Hi, "Session") => Some("सत्र"),
        (Locale::Ta, "Session") => Some("அமர்வு"),
        (Locale::Ar, "Session") => Some("الجلسة"),

        (Locale::Hi, "Expires") => Some("समाप्ति"),
        (Locale::Ta, "Expires") => Some("காலா���தி"),
        (Locale::Ar, "Expires") => Some("تنتهي"),

        (Locale::Hi, "Password to disable") => Some("बंद करने के लिए पासवर्ड"),
        (Locale::Ta, "Password to disable") => Some("முடக்க கடவுச்சொல்"),
        (Locale::Ar, "Password to disable") => Some("كلمة المرور للتعطيل"),

        (Locale::Hi, "6-digit code") => Some("6-अंकीय कोड"),
        (Locale::Ta, "6-digit code") => Some("6 இலக்கக் குறியீடு"),
        (Locale::Ar, "6-digit code") => Some("رمز مكوّن من 6 أرقام"),

        (Locale::Hi, "Light · Paper") => Some("हल्का · कागज़"),
        (Locale::Ta, "Light · Paper") => Some("ஒளி · தாள்"),
        (Locale::Ar, "Light · Paper") => Some("فاتح · ورق"),

        (Locale::Hi, "Dark · Graphite") => Some("गहरा · ग्रेफाइट"),
        (Locale::Ta, "Dark · Graphite") => Some("இருள் · கிராஃபைட்"),
        (Locale::Ar, "Dark · Graphite") => Some("داكن · جرافيت"),

        (Locale::Hi, "Comfortable") => Some("आरामदायक"),
        (Locale::Ta, "Comfortable") => Some("வசதியானது"),
        (Locale::Ar, "Comfortable") => Some("مريح"),

        (Locale::Hi, "Compact") => Some("संक्षिप्त"),
        (Locale::Ta, "Compact") => Some("சுருக்கம்"),
        (Locale::Ar, "Compact") => Some("مضغوط"),

        (Locale::Hi, "Student not found") => Some("छात्र नहीं मिला"),
        (Locale::Ta, "Student not found") => Some("மாணவர் கிடைக்கவில்லை"),
        (Locale::Ar, "Student not found") => Some("لم يتم العثور على الطالب"),

        (Locale::Hi, "Batch") => Some("बैच"),
        (Locale::Ta, "Batch") => Some("தொகுதி"),
        (Locale::Ar, "Batch") => Some("الدفعة"),

        (Locale::Hi, "Phone") => Some("फ़ोन"),
        (Locale::Ta, "Phone") => Some("தொலைபேசி"),
        (Locale::Ar, "Phone") => Some("الهاتف"),

        (Locale::Hi, "Guardian") => Some("अभिभावक"),
        (Locale::Ta, "Guardian") => Some("பாதுகாவலர்"),
        (Locale::Ar, "Guardian") => Some("الولي"),

        (Locale::Hi, "Admitted") => Some("प्रवेशित"),
        (Locale::Ta, "Admitted") => Some("சேர்க்கப்பட்டது"),
        (Locale::Ar, "Admitted") => Some("تم القبول"),

        (Locale::Hi, "Suspend") => Some("निलंबित करें"),
        (Locale::Ta, "Suspend") => Some("இடைநிறுத்து"),
        (Locale::Ar, "Suspend") => Some("تعليق"),

        (Locale::Hi, "Reactivate") => Some("पुनः सक्रिय करें"),
        (Locale::Ta, "Reactivate") => Some("மீண்டும் இயக்கு"),
        (Locale::Ar, "Reactivate") => Some("إعادة تفعيل"),

        (Locale::Hi, "ID card") => Some("आईडी कार्ड"),
        (Locale::Ta, "ID card") => Some("அடையாள அட்டை"),
        (Locale::Ar, "ID card") => Some("بطاقة الهوية"),

        (Locale::Hi, "Bonafide") => Some("बोनाफाइड"),
        (Locale::Ta, "Bonafide") => Some("போனாஃபைடு"),
        (Locale::Ar, "Bonafide") => Some("شهادة حسن السيرة"),

        (Locale::Hi, "Download PDF") => Some("PDF डाउनलोड करें"),
        (Locale::Ta, "Download PDF") => Some("PDF பதிவிறக்கு"),
        (Locale::Ar, "Download PDF") => Some("تنزيل PDF"),

        (Locale::Hi, "Student record") => Some("छात्र रिकॉर्ड"),
        (Locale::Ta, "Student record") => Some("மாணவர் பதிவு"),
        (Locale::Ar, "Student record") => Some("سجل الطالب"),

        (Locale::Hi, "Student detail") => Some("छात्र विवरण"),
        (Locale::Ta, "Student detail") => Some("மாணவர் விவரம்"),
        (Locale::Ar, "Student detail") => Some("تفاصيل الطالب"),

        (Locale::Hi, "Back to students") => Some("छात्रों पर वापस"),
        (Locale::Ta, "Back to students") => Some("மாணவர்களுக்குத் திரும்பு"),
        (Locale::Ar, "Back to students") => Some("العودة إلى الطلاب"),

        (Locale::Hi, "Record") => Some("रिकॉर्ड"),
        (Locale::Ta, "Record") => Some("பதிவு"),
        (Locale::Ar, "Record") => Some("السجل"),

        (Locale::Hi, "Detail") => Some("विवरण"),
        (Locale::Ta, "Detail") => Some("விவரம்"),
        (Locale::Ar, "Detail") => Some("التفاصيل"),

        (Locale::Hi, "Manage records") => Some("रिकॉर्ड प्रबंधित करें"),
        (Locale::Ta, "Manage records") => Some("பதிவுகளை நிர்வகி"),
        (Locale::Ar, "Manage records") => Some("إدارة السجلات"),

        (Locale::Hi, "New value") => Some("नया मान"),
        (Locale::Ta, "New value") => Some("புதிய மதிப்பு"),
        (Locale::Ar, "New value") => Some("قيمة جديدة"),

        (Locale::Hi, "Delete") => Some("हटाएँ"),
        (Locale::Ta, "Delete") => Some("நீக்கு"),
        (Locale::Ar, "Delete") => Some("حذف"),

        (Locale::Hi, "Full name") => Some("पूरा नाम"),
        (Locale::Ta, "Full name") => Some("முழுப் பெயர்"),
        (Locale::Ar, "Full name") => Some("الاسم الكامل"),

        (Locale::Hi, "Admission number") => Some("प्रवेश संख्या"),
        (Locale::Ta, "Admission number") => Some("சேர்க்கை எண்"),
        (Locale::Ar, "Admission number") => Some("رقم القبول"),

        (Locale::Hi, "Guardian name") => Some("अभिभावक का नाम"),
        (Locale::Ta, "Guardian name") => Some("பாதுகாவலர் பெயர்"),
        (Locale::Ar, "Guardian name") => Some("اسم الولي"),

        (Locale::Hi, "Create student") => Some("छात्र बनाएँ"),
        (Locale::Ta, "Create student") => Some("மாணவரை உருவாக்கு"),
        (Locale::Ar, "Create student") => Some("إنشاء طالب"),

        (Locale::Hi, "Import students from CSV") => Some("CSV से छात्र आयात करें"),
        (Locale::Ta, "Import students from CSV") => Some("CSV இல் இருந்து மாணவர்களை இறக்கு"),
        (Locale::Ar, "Import students from CSV") => Some("استيراد الطلاب من CSV"),

        (Locale::Hi, "Close") => Some("बंद करें"),
        (Locale::Ta, "Close") => Some("மூடு"),
        (Locale::Ar, "Close") => Some("إغلاق"),

        (Locale::Hi, "Import") => Some("आयात करें"),
        (Locale::Ta, "Import") => Some("இறக்கு"),
        (Locale::Ar, "Import") => Some("استيراد"),

        (Locale::Hi, "Temporary password") => Some("अस्थायी पासवर्ड"),
        (Locale::Ta, "Temporary password") => Some("தற்காலிக கடவுச்சொல்"),
        (Locale::Ar, "Temporary password") => Some("كلمة مرور مؤقتة"),

        (Locale::Hi, "Role") => Some("भूमिका"),
        (Locale::Ta, "Role") => Some("பாத��திரம்"),
        (Locale::Ar, "Role") => Some("الدور"),

        (Locale::Hi, "Create user") => Some("उपयोगकर्ता बनाएँ"),
        (Locale::Ta, "Create user") => Some("பயனரை உருவாக்கு"),
        (Locale::Ar, "Create user") => Some("إنشاء مستخدم"),

        (Locale::Hi, "Page not found") => Some("पृष्ठ नहीं मिला"),
        (Locale::Ta, "Page not found") => Some("பக்கம் கிடைக்கவில்லை"),
        (Locale::Ar, "Page not found") => Some("الصفحة غير موجودة"),

        (Locale::Hi, "Go to dashboard") => Some("डैशबोर्ड पर जाएँ"),
        (Locale::Ta, "Go to dashboard") => Some("டாஷ்போர்டுக்குச் செல்"),
        (Locale::Ar, "Go to dashboard") => Some("الذهاب إلى لوحة التحكم"),

        (Locale::Hi, "Push notifications") => Some("पुश सूचनाएँ"),
        (Locale::Ta, "Push notifications") => Some("புஷ் அறிவிப்புகள்"),
        (Locale::Ar, "Push notifications") => Some("الإشعارات الفورية"),

        (Locale::Hi, "Fee, attendance and result alerts on this device.") => {
            Some("इस डिवाइस पर शुल्क, उपस्थिति और परिणाम अलर्ट।")
        }
        (Locale::Ta, "Fee, attendance and result alerts on this device.") => {
            Some("இந்த சாதனத்தில் கட்டணம், வருகை மற்றும் முடிவு அறிவிப்புகள்.")
        }
        (Locale::Ar, "Fee, attendance and result alerts on this device.") => {
            Some("تنبيهات الرسوم والحضور والنتائج على هذا الجهاز.")
        }

        (Locale::Hi, "Enable push notifications") => Some("पुश सूचनाएँ चालू करें"),
        (Locale::Ta, "Enable push notifications") => Some("புஷ் அறிவிப்புகளை இயக்கு"),
        (Locale::Ar, "Enable push notifications") => Some("تفعيل الإشعارات الفورية"),

        (Locale::Hi, "Offer letter") => Some("प्रस्ताव पत्र"),
        (Locale::Ta, "Offer letter") => Some("சலுகைக் கடிதம்"),
        (Locale::Ar, "Offer letter") => Some("خطاب العرض"),
        (Locale::Hi, "Ledger") => Some("लेजर"),
        (Locale::Ta, "Ledger") => Some("பேரேடு"),
        (Locale::Ar, "Ledger") => Some("دفتر الأستاذ"),

        (Locale::Hi, "Post voucher") => Some("वाउचर दर्ज करें"),
        (Locale::Ta, "Post voucher") => Some("வவுச்சரை பதிவு"),
        (Locale::Ar, "Post voucher") => Some("ترحيل قسيمة"),

        (Locale::Hi, "Trial balance") => Some("परीक्षण शेष"),
        (Locale::Ta, "Trial balance") => Some("இருப்பு சோதனை"),
        (Locale::Ar, "Trial balance") => Some("ميزان المراجعة"),

        (Locale::Hi, "Chart of accounts") => Some("लेखा खाता सूची"),
        (Locale::Ta, "Chart of accounts") => Some("கணக்கு அட்டவணை"),
        (Locale::Ar, "Chart of accounts") => Some("شجرة الحسابات"),

        (Locale::Hi, "Vouchers") => Some("वाउचर"),
        (Locale::Ta, "Vouchers") => Some("வவுச்சர்கள்"),
        (Locale::Ar, "Vouchers") => Some("القسائم"),

        (Locale::Hi, "Voucher") => Some("वाउचर"),
        (Locale::Ta, "Voucher") => Some("வவுச்சர்"),
        (Locale::Ar, "Voucher") => Some("قسيمة"),

        (Locale::Hi, "Account head") => Some("खाता शीर्ष"),
        (Locale::Ta, "Account head") => Some("கணக்கு தலைப்பு"),
        (Locale::Ar, "Account head") => Some("رأس الحساب"),

        (Locale::Hi, "Add account head") => Some("खाता शीर्ष जोड़ें"),
        (Locale::Ta, "Add account head") => Some("கணக்கு தலைப்பைச் சேர்"),
        (Locale::Ar, "Add account head") => Some("إضافة رأس حساب"),

        (Locale::Hi, "Code") => Some("कोड"),
        (Locale::Ta, "Code") => Some("குறியீடு"),
        (Locale::Ar, "Code") => Some("الرمز"),

        (Locale::Hi, "Name") => Some("नाम"),
        (Locale::Ta, "Name") => Some("பெயர்"),
        (Locale::Ar, "Name") => Some("الاسم"),

        (Locale::Hi, "Debit") => Some("नामे"),
        (Locale::Ta, "Debit") => Some("பற்று"),
        (Locale::Ar, "Debit") => Some("مدين"),

        (Locale::Hi, "Credit") => Some("जमा"),
        (Locale::Ta, "Credit") => Some("வரவு"),
        (Locale::Ar, "Credit") => Some("دائن"),

        (Locale::Hi, "Date") => Some("दिनांक"),
        (Locale::Ta, "Date") => Some("தேதி"),
        (Locale::Ar, "Date") => Some("التاريخ"),

        (Locale::Hi, "Narration") => Some("विवरण"),
        (Locale::Ta, "Narration") => Some("விவரிப்பு"),
        (Locale::Ar, "Narration") => Some("البيان"),

        (Locale::Hi, "Income") => Some("आय"),
        (Locale::Ta, "Income") => Some("வருவாய்"),
        (Locale::Ar, "Income") => Some("الإيرادات"),

        (Locale::Hi, "Expense") => Some("व्यय"),
        (Locale::Ta, "Expense") => Some("செலவு"),
        (Locale::Ar, "Expense") => Some("المصروفات"),

        (Locale::Hi, "Refunds") => Some("धनवापसी"),
        (Locale::Ta, "Refunds") => Some("திருப்பிச் செலுத்தல்கள்"),
        (Locale::Ar, "Refunds") => Some("المبالغ المستردة"),

        (Locale::Hi, "Payment") => Some("भुगतान"),
        (Locale::Ta, "Payment") => Some("பணம் செலுத்தல்"),
        (Locale::Ar, "Payment") => Some("الدفعة"),

        (Locale::Hi, "Reason") => Some("कारण"),
        (Locale::Ta, "Reason") => Some("காரணம்"),
        (Locale::Ar, "Reason") => Some("السبب"),

        (Locale::Hi, "Request refund") => Some("धनवापसी अनुरोध"),
        (Locale::Ta, "Request refund") => Some("திருப்பிச் செலுத்தலைக் கோரு"),
        (Locale::Ar, "Request refund") => Some("طلب استرداد"),

        (Locale::Hi, "Process") => Some("संसाधित करें"),
        (Locale::Ta, "Process") => Some("செயலாக்கு"),
        (Locale::Ar, "Process") => Some("معالجة"),

        (Locale::Hi, "Apply for admission") => Some("प्रवेश के लिए आवेदन करें"),
        (Locale::Ta, "Apply for admission") => Some("சேர்க்கைக்கு விண்ணப்பிக்கவும்"),
        (Locale::Ar, "Apply for admission") => Some("التقديم للقبول"),

        (
            Locale::Hi,
            "No account is needed. Use the institution code shared by the admissions office.",
        ) => Some("खाते की आवश्यकता नहीं है। प्रवेश कार्यालय द्वारा दिया गया संस्थान कोड उपयोग करें।"),
        (
            Locale::Ta,
            "No account is needed. Use the institution code shared by the admissions office.",
        ) => Some("கணக்கு தேவையில்லை. சேர்க்கை அலுவலகம் வழங்கிய நிறுவனக் குறியீட்டைப் பயன்படுத்தவும்."),
        (
            Locale::Ar,
            "No account is needed. Use the institution code shared by the admissions office.",
        ) => Some("لا حاجة إلى حساب. استخدم رمز المؤسسة الذي يشاركه مكتب القبول."),

        (Locale::Hi, "Application form") => Some("आवेदन फ़ॉर्म"),
        (Locale::Ta, "Application form") => Some("விண்ணப்பப் படிவம்"),
        (Locale::Ar, "Application form") => Some("نموذج الطلب"),

        (Locale::Hi, "Institution code") => Some("संस्थान कोड"),
        (Locale::Ta, "Institution code") => Some("நிறுவனக் குறியீடு"),
        (Locale::Ar, "Institution code") => Some("رمز المؤسسة"),

        (Locale::Hi, "Continue") => Some("जारी रखें"),
        (Locale::Ta, "Continue") => Some("தொடர்"),
        (Locale::Ar, "Continue") => Some("متابعة"),

        (Locale::Hi, "Admission cycle") => Some("प्रवेश चक्र"),
        (Locale::Ta, "Admission cycle") => Some("சேர்க்கை சுழற்சி"),
        (Locale::Ar, "Admission cycle") => Some("دورة القبول"),

        (Locale::Hi, "No open admission cycles") => Some("कोई खुला प्रवेश चक्र नहीं"),
        (Locale::Ta, "No open admission cycles") => Some("திறந்த சேர்க்கை சுழற்சிகள் இல்லை"),
        (Locale::Ar, "No open admission cycles") => Some("لا توجد دورات قبول مفتوحة"),

        (Locale::Hi, "Statement") => Some("वक्तव्य"),
        (Locale::Ta, "Statement") => Some("அறிக்கை"),
        (Locale::Ar, "Statement") => Some("بيان"),

        (Locale::Hi, "Submit application") => Some("आवेदन जमा करें"),
        (Locale::Ta, "Submit application") => Some("விண்ணப்பத்தைச் சமர்ப்பி"),
        (Locale::Ar, "Submit application") => Some("تقديم الطلب"),

        (Locale::Hi, "Application submitted") => Some("आवेदन जमा हुआ"),
        (Locale::Ta, "Application submitted") => Some("விண்ணப்பம் சமர்ப்பிக்கப்பட்டது"),
        (Locale::Ar, "Application submitted") => Some("تم تقديم الطلب"),

        (Locale::Hi, "Your application number") => Some("आपका आवेदन क्रमांक"),
        (Locale::Ta, "Your application number") => Some("உங்கள் விண்ணப்ப எண்"),
        (Locale::Ar, "Your application number") => Some("رقم طلبك"),

        (Locale::Hi, "Keep it safe; the admissions office uses it to track your application.") => {
            Some("इसे सुरक्षित रखें; प्रवेश कार्यालय इसका उपयोग आपके आवेदन को ट्रैक करने के लिए करता है।")
        }
        (Locale::Ta, "Keep it safe; the admissions office uses it to track your application.") => {
            Some("இதைப் பாதுகாப்பாக வைத்திருங்கள்; உங்கள் விண்ணப்பத்தைக் கண்காணிக்க சேர்க்கை அலுவலகம் இதைப் பயன்படுத்தும்.")
        }
        (Locale::Ar, "Keep it safe; the admissions office uses it to track your application.") => {
            Some("احتفظ به؛ يستخدمه مكتب القبول لتتبع طلبك.")
        }

        (Locale::Hi, "Back to sign in") => Some("साइन इन पर वापस"),
        (Locale::Ta, "Back to sign in") => Some("உள்நுழைவுக்குத் திரும்பு"),
        (Locale::Ar, "Back to sign in") => Some("العودة لتسجيل الدخول"),

        (Locale::Hi, "Leave requests") => Some("अवकाश अनुरोध"),
        (Locale::Ta, "Leave requests") => Some("விடுப்பு கோரிக்கைகள்"),
        (Locale::Ar, "Leave requests") => Some("طلبات الإجازة"),

        (Locale::Hi, "Leave type") => Some("अवकाश प्रकार"),
        (Locale::Ta, "Leave type") => Some("விடுப்பு வகை"),
        (Locale::Ar, "Leave type") => Some("نوع الإجازة"),

        (Locale::Hi, "Myself") => Some("स्वयं"),
        (Locale::Ta, "Myself") => Some("நானே"),
        (Locale::Ar, "Myself") => Some("أنا"),

        (Locale::Hi, "Medical") => Some("चिकित्सा"),
        (Locale::Ta, "Medical") => Some("மருத்துவம்"),
        (Locale::Ar, "Medical") => Some("طبي"),

        (Locale::Hi, "Casual") => Some("आकस्मिक"),
        (Locale::Ta, "Casual") => Some("தற்செயல்"),
        (Locale::Ar, "Casual") => Some("عرضية"),

        (Locale::Hi, "Duty") => Some("ड्यूटी"),
        (Locale::Ta, "Duty") => Some("பணி"),
        (Locale::Ar, "Duty") => Some("واجب"),

        (Locale::Hi, "From") => Some("से"),
        (Locale::Ta, "From") => Some("முதல்"),
        (Locale::Ar, "From") => Some("من"),

        (Locale::Hi, "To") => Some("तक"),
        (Locale::Ta, "To") => Some("வரை"),
        (Locale::Ar, "To") => Some("إلى"),

        (Locale::Hi, "Days") => Some("दिन"),
        (Locale::Ta, "Days") => Some("நாட்கள்"),
        (Locale::Ar, "Days") => Some("الأيام"),

        (Locale::Hi, "File leave") => Some("अवकाश दर्ज करें"),
        (Locale::Ta, "File leave") => Some("விடுப்பை பதிவு"),
        (Locale::Ar, "File leave") => Some("تقديم إجازة"),

        (Locale::Hi, "New assignment") => Some("नया असाइनमेंट"),
        (Locale::Ta, "New assignment") => Some("புதிய பணி"),
        (Locale::Ar, "New assignment") => Some("واجب جديد"),

        (Locale::Hi, "Course") => Some("पाठ्यक्रम"),
        (Locale::Ta, "Course") => Some("பாடநெறி"),
        (Locale::Ar, "Course") => Some("المقرر"),

        (Locale::Hi, "Due date") => Some("देय तिथि"),
        (Locale::Ta, "Due date") => Some("கடைசி தேதி"),
        (Locale::Ar, "Due date") => Some("تاريخ الاستحقاق"),

        (Locale::Hi, "Max marks") => Some("अधिकतम अंक"),
        (Locale::Ta, "Max marks") => Some("அதிகபட்ச மதிப்பெண்கள்"),
        (Locale::Ar, "Max marks") => Some("الحد الأقصى للدرجات"),

        (Locale::Hi, "Instructions") => Some("निर्देश"),
        (Locale::Ta, "Instructions") => Some("வழிமுறைகள்"),
        (Locale::Ar, "Instructions") => Some("التعليمات"),

        (Locale::Hi, "Create") => Some("बनाएँ"),
        (Locale::Ta, "Create") => Some("உருவாக்கு"),
        (Locale::Ar, "Create") => Some("إنشاء"),

        (Locale::Hi, "Submit work") => Some("कार्य जमा करें"),
        (Locale::Ta, "Submit work") => Some("பணியைச் சமர்ப்பி"),
        (Locale::Ar, "Submit work") => Some("تقديم العمل"),

        (Locale::Hi, "Assignment") => Some("असाइनमेंट"),
        (Locale::Ta, "Assignment") => Some("பணி"),
        (Locale::Ar, "Assignment") => Some("الواجب"),

        (Locale::Hi, "Assignments") => Some("असाइनमेंट"),
        (Locale::Ta, "Assignments") => Some("பணிகள்"),
        (Locale::Ar, "Assignments") => Some("الواجبات"),

        (Locale::Hi, "Submissions") => Some("जमा प्रविष्टियाँ"),
        (Locale::Ta, "Submissions") => Some("சமர்ப்பிப்புகள்"),
        (Locale::Ar, "Submissions") => Some("التسليمات"),

        (Locale::Hi, "Open") => Some("खोलें"),
        (Locale::Ta, "Open") => Some("திற"),
        (Locale::Ar, "Open") => Some("فتح"),

        (Locale::Hi, "Submitted") => Some("जमा"),
        (Locale::Ta, "Submitted") => Some("சமர்ப்பிக்கப்பட்டது"),
        (Locale::Ar, "Submitted") => Some("تم التقديم"),

        (Locale::Hi, "Grade") => Some("श्रेणी दें"),
        (Locale::Ta, "Grade") => Some("தரமிடு"),
        (Locale::Ar, "Grade") => Some("التقييم"),

        (Locale::Hi, "Save grade") => Some("श्रेणी सहेजें"),
        (Locale::Ta, "Save grade") => Some("தரத்தைச் சேமி"),
        (Locale::Ar, "Save grade") => Some("حفظ التقييم"),

        (Locale::Hi, "Outpasses") => Some("पास अनुरोध"),
        (Locale::Ta, "Outpasses") => Some("வெளியேறும் அனுமதிகள்"),
        (Locale::Ar, "Outpasses") => Some("تصاريح الخروج"),

        (Locale::Hi, "Request outpass") => Some("पास अनुरोध करें"),
        (Locale::Ta, "Request outpass") => Some("அனுமதியைக் கோரு"),
        (Locale::Ar, "Request outpass") => Some("طلب تصريح خروج"),

        (Locale::Hi, "Mess") => Some("भोजन"),
        (Locale::Ta, "Mess") => Some("உணவகம்"),
        (Locale::Ar, "Mess") => Some("المقصف"),

        (Locale::Hi, "Plan") => Some("योजना"),
        (Locale::Ta, "Plan") => Some("திட்டம்"),
        (Locale::Ar, "Plan") => Some("الخطة"),

        (Locale::Hi, "Subscribe") => Some("सदस्यता लें"),
        (Locale::Ta, "Subscribe") => Some("சந்தா"),
        (Locale::Ar, "Subscribe") => Some("اشتراك"),

        (Locale::Hi, "Plan name") => Some("योजना नाम"),
        (Locale::Ta, "Plan name") => Some("திட்டப் பெயர்"),
        (Locale::Ar, "Plan name") => Some("اسم الخطة"),

        (Locale::Hi, "Monthly fee (paise)") => Some("मासिक शुल्क (पैसे)"),
        (Locale::Ta, "Monthly fee (paise)") => Some("மாதக் கட்டணம் (பைசா)"),
        (Locale::Ar, "Monthly fee (paise)") => Some("الرسم الشهري (بيسة)"),

        (Locale::Hi, "Create plan") => Some("योजना बनाएँ"),
        (Locale::Ta, "Create plan") => Some("திட்டத்தை உருவாக்கு"),
        (Locale::Ar, "Create plan") => Some("إنشاء خطة"),

        (Locale::Hi, "Fleet") => Some("वाहन बेड़ा"),
        (Locale::Ta, "Fleet") => Some("வாகனத் தொகுப்பு"),
        (Locale::Ar, "Fleet") => Some("الأسطول"),

        (Locale::Hi, "Registration") => Some("पंजीकरण"),
        (Locale::Ta, "Registration") => Some("பதிவு"),
        (Locale::Ar, "Registration") => Some("التسجيل"),

        (Locale::Hi, "Capacity") => Some("क्षमता"),
        (Locale::Ta, "Capacity") => Some("கொள்ளளவு"),
        (Locale::Ar, "Capacity") => Some("السعة"),

        (Locale::Hi, "Model") => Some("मॉडल"),
        (Locale::Ta, "Model") => Some("மாடல்"),
        (Locale::Ar, "Model") => Some("الطراز"),

        (Locale::Hi, "Add vehicle") => Some("वाहन जोड़ें"),
        (Locale::Ta, "Add vehicle") => Some("வாகனத்தைச் சேர்"),
        (Locale::Ar, "Add vehicle") => Some("إضافة مركبة"),

        (Locale::Hi, "Driver name") => Some("चालक का नाम"),
        (Locale::Ta, "Driver name") => Some("ஓட்டுநர் பெயர்"),
        (Locale::Ar, "Driver name") => Some("اسم السائق"),

        (Locale::Hi, "Licence number") => Some("लाइसेंस संख्या"),
        (Locale::Ta, "Licence number") => Some("உரிம எண்"),
        (Locale::Ar, "Licence number") => Some("رقم الرخصة"),

        (Locale::Hi, "Add driver") => Some("चालक जोड़ें"),
        (Locale::Ta, "Add driver") => Some("ஓட்டுநரைச் சேர்"),
        (Locale::Ar, "Add driver") => Some("إضافة سائق"),

        (Locale::Hi, "Human resources") => Some("मानव संसाधन"),
        (Locale::Ta, "Human resources") => Some("மனித வளம்"),
        (Locale::Ar, "Human resources") => Some("الموارد البشرية"),

        (Locale::Hi, "Staff attendance") => Some("कर्मचारी उपस्थिति"),
        (Locale::Ta, "Staff attendance") => Some("பணியாளர் வருகை"),
        (Locale::Ar, "Staff attendance") => Some("حضور الموظفين"),

        (Locale::Hi, "Present") => Some("उपस्थित"),
        (Locale::Ta, "Present") => Some("வருகை"),
        (Locale::Ar, "Present") => Some("حاضر"),

        (Locale::Hi, "Absent") => Some("अनुपस्थित"),
        (Locale::Ta, "Absent") => Some("வராதது"),
        (Locale::Ar, "Absent") => Some("غائب"),

        (Locale::Hi, "Half day") => Some("आधा दिन"),
        (Locale::Ta, "Half day") => Some("அரை நாள்"),
        (Locale::Ar, "Half day") => Some("نصف يوم"),

        (Locale::Hi, "On leave") => Some("अवकाश पर"),
        (Locale::Ta, "On leave") => Some("விடுப்பில்"),
        (Locale::Ar, "On leave") => Some("في إجازة"),

        (Locale::Hi, "On duty") => Some("ड्यूटी पर"),
        (Locale::Ta, "On duty") => Some("பணியில்"),
        (Locale::Ar, "On duty") => Some("في المهمة"),

        (Locale::Hi, "Mark attendance") => Some("उपस्थिति दर्ज करें"),
        (Locale::Ta, "Mark attendance") => Some("வருகையைப் பதிவு"),
        (Locale::Ar, "Mark attendance") => Some("تسجيل الحضور"),

        (Locale::Hi, "Check in") => Some("प्रवेश"),
        (Locale::Ta, "Check in") => Some("உள்நுழைவு"),
        (Locale::Ar, "Check in") => Some("تسجيل الحضور"),

        (Locale::Hi, "Check out") => Some("निकास"),
        (Locale::Ta, "Check out") => Some("வெளியேறுதல்"),
        (Locale::Ar, "Check out") => Some("تسجيل الانصراف"),

        (Locale::Hi, "Leave types") => Some("अवकाश प्रकार"),
        (Locale::Ta, "Leave types") => Some("விடுப்பு வகைகள்"),
        (Locale::Ar, "Leave types") => Some("أنواع الإجازة"),

        (Locale::Hi, "Annual quota") => Some("वार्षिक कोटा"),
        (Locale::Ta, "Annual quota") => Some("ஆண்டு ஒதுக்கீடு"),
        (Locale::Ar, "Annual quota") => Some("الحصة السنوية"),

        (Locale::Hi, "Add leave type") => Some("अवकाश प्रकार जोड़ें"),
        (Locale::Ta, "Add leave type") => Some("விடுப்பு வகையைச் சேர்"),
        (Locale::Ar, "Add leave type") => Some("إضافة نوع إجازة"),

        (Locale::Hi, "Request leave") => Some("अवकाश अनुरोध"),
        (Locale::Ta, "Request leave") => Some("விடுப்புக் கோரு"),
        (Locale::Ar, "Request leave") => Some("طلب إجازة"),

        (Locale::Hi, "Discussions") => Some("चर्चाएँ"),
        (Locale::Ta, "Discussions") => Some("கலந்துரையாடல்கள்"),
        (Locale::Ar, "Discussions") => Some("المناقشات"),

        (Locale::Hi, "Message") => Some("संदेश"),
        (Locale::Ta, "Message") => Some("செய்தி"),
        (Locale::Ar, "Message") => Some("الرسالة"),

        (Locale::Hi, "Post discussion") => Some("चर्चा पोस्ट करें"),
        (Locale::Ta, "Post discussion") => Some("கலந்துரையாடலை இடு"),
        (Locale::Ar, "Post discussion") => Some("نشر مناقشة"),

        (Locale::Hi, "Discussion") => Some("चर्चा"),
        (Locale::Ta, "Discussion") => Some("கலந்துரையாடல்"),
        (Locale::Ar, "Discussion") => Some("المناقشة"),

        (Locale::Hi, "Replies") => Some("उत्तर"),
        (Locale::Ta, "Replies") => Some("பதில்கள்"),
        (Locale::Ar, "Replies") => Some("الردود"),

        (Locale::Hi, "Reply") => Some("उत्तर दें"),
        (Locale::Ta, "Reply") => Some("பதில்"),
        (Locale::Ar, "Reply") => Some("رد"),

        (Locale::Hi, "Quizzes") => Some("प्रश्नोत्तरी"),
        (Locale::Ta, "Quizzes") => Some("வினாடி வினாக்கள்"),
        (Locale::Ar, "Quizzes") => Some("الاختبارات القصيرة"),

        (Locale::Hi, "Score") => Some("स्कोर"),
        (Locale::Ta, "Score") => Some("மதிப்பெண்"),
        (Locale::Ar, "Score") => Some("الدرجة"),

        (Locale::Hi, "Submit quiz") => Some("प्रश्नोत्तरी जमा करें"),
        (Locale::Ta, "Submit quiz") => Some("வினாடி வினாவைச் சமர்ப்பி"),
        (Locale::Ar, "Submit quiz") => Some("تسليم الاختبار"),

        (Locale::Hi, "Minutes") => Some("मिनट"),
        (Locale::Ta, "Minutes") => Some("நிமிடங்கள்"),
        (Locale::Ar, "Minutes") => Some("الدقائق"),

        (Locale::Hi, "Max attempts") => Some("अधिकतम प्रयास"),
        (Locale::Ta, "Max attempts") => Some("அதிகபட்ச முயற்சிகள்"),
        (Locale::Ar, "Max attempts") => Some("الحد الأقصى للمحاولات"),

        (Locale::Hi, "Option A") => Some("विकल्प A"),
        (Locale::Ta, "Option A") => Some("விருப்பம் A"),
        (Locale::Ar, "Option A") => Some("الخيار أ"),

        (Locale::Hi, "Option B") => Some("विकल्प B"),
        (Locale::Ta, "Option B") => Some("விருப்பம் B"),
        (Locale::Ar, "Option B") => Some("الخيار ب"),

        (Locale::Hi, "Option C") => Some("विकल्प C"),
        (Locale::Ta, "Option C") => Some("விருப்பம் C"),
        (Locale::Ar, "Option C") => Some("الخيار ج"),

        (Locale::Hi, "Option D") => Some("विकल्प D"),
        (Locale::Ta, "Option D") => Some("விருப்பம் D"),
        (Locale::Ar, "Option D") => Some("الخيار د"),

        (Locale::Hi, "Correct option") => Some("सही विकल्प"),
        (Locale::Ta, "Correct option") => Some("சரியான விருப்பம்"),
        (Locale::Ar, "Correct option") => Some("الخيار الصحيح"),

        (Locale::Hi, "Add question") => Some("प्रश्न जोड़ें"),
        (Locale::Ta, "Add question") => Some("வினாவைச் சேர்"),
        (Locale::Ar, "Add question") => Some("إضافة سؤال"),

        (Locale::Hi, "Create quiz") => Some("प्रश्नोत्तरी बनाएँ"),
        (Locale::Ta, "Create quiz") => Some("வினாடி வினாவை உருவாக்கு"),
        (Locale::Ar, "Create quiz") => Some("إنشاء اختبار"),

        (Locale::Hi, "Quiz") => Some("प्रश्नोत्तरी"),
        (Locale::Ta, "Quiz") => Some("வினாடி வினா"),
        (Locale::Ar, "Quiz") => Some("اختبار قصير"),

        (Locale::Hi, "Questions") => Some("प्रश्न"),
        (Locale::Ta, "Questions") => Some("வினாக்கள்"),
        (Locale::Ar, "Questions") => Some("الأسئلة"),

        (Locale::Hi, "Attempts") => Some("प्रयास"),
        (Locale::Ta, "Attempts") => Some("முயற்சிகள்"),
        (Locale::Ar, "Attempts") => Some("المحاولات"),

        (Locale::Hi, "Concessions") => Some("छूट"),
        (Locale::Ta, "Concessions") => Some("சலுகைகள்"),
        (Locale::Ar, "Concessions") => Some("التنازلات"),

        (Locale::Hi, "New concession") => Some("नई छूट"),
        (Locale::Ta, "New concession") => Some("புதிய சலுகை"),
        (Locale::Ar, "New concession") => Some("تنازل جديد"),

        (Locale::Hi, "Percent") => Some("प्रतिशत"),
        (Locale::Ta, "Percent") => Some("சதவீதம்"),
        (Locale::Ar, "Percent") => Some("نسبة مئوية"),

        (Locale::Hi, "Fixed amount") => Some("निश्चित राशि"),
        (Locale::Ta, "Fixed amount") => Some("நிலையான தொகை"),
        (Locale::Ar, "Fixed amount") => Some("مبلغ ثابت"),

        (Locale::Hi, "Request concession") => Some("छूट अनुरोध"),
        (Locale::Ta, "Request concession") => Some("சலுகையைக் கோரு"),
        (Locale::Ar, "Request concession") => Some("طلب تنازل"),

        (Locale::Hi, "Event") => Some("कार्यक्रम"),
        (Locale::Ta, "Event") => Some("நிகழ்வு"),
        (Locale::Ar, "Event") => Some("الفعالية"),

        (Locale::Hi, "Attended") => Some("उपस्थित"),
        (Locale::Ta, "Attended") => Some("கலந்துகொண்டது"),
        (Locale::Ar, "Attended") => Some("حضر"),

        (Locale::Hi, "Registered") => Some("पंजीकृत"),
        (Locale::Ta, "Registered") => Some("பதிவு செய்யப்பட்டது"),
        (Locale::Ar, "Registered") => Some("مسجل"),

        (Locale::Hi, "Register") => Some("पंजीकरण"),
        (Locale::Ta, "Register") => Some("பதிவு செய்"),
        (Locale::Ar, "Register") => Some("تسجيل"),

        (Locale::Hi, "My registrations") => Some("मेरे पंजीकरण"),
        (Locale::Ta, "My registrations") => Some("எனது பதிவுகள்"),
        (Locale::Ar, "My registrations") => Some("تسجيلاتي"),

        (Locale::Hi, "Attendees") => Some("उपस्थित लोग"),
        (Locale::Ta, "Attendees") => Some("பங்கேற்பாளர்கள்"),
        (Locale::Ar, "Attendees") => Some("الحاضرون"),

        (Locale::Hi, "Attendee") => Some("प्रतिभागी"),
        (Locale::Ta, "Attendee") => Some("பங்கேற்பாளர்"),
        (Locale::Ar, "Attendee") => Some("الحاضر"),

        (Locale::Hi, "Mark absent") => Some("अनुपस्थित चिह्नित करें"),
        (Locale::Ta, "Mark absent") => Some("வராததாகக் குறி"),
        (Locale::Ar, "Mark absent") => Some("تحديد كغائب"),

        (Locale::Hi, "Mark attended") => Some("उपस्थित चिह्नित करें"),
        (Locale::Ta, "Mark attended") => Some("வந்ததாகக் குறி"),
        (Locale::Ar, "Mark attended") => Some("تحديد كحاضر"),

        (Locale::Hi, "Materials") => Some("अध्ययन सामग्री"),
        (Locale::Ta, "Materials") => Some("பாடப்பொருட்கள்"),
        (Locale::Ar, "Materials") => Some("المواد"),

        (Locale::Hi, "Link") => Some("लिंक"),
        (Locale::Ta, "Link") => Some("இணைப்பு"),
        (Locale::Ar, "Link") => Some("رابط"),

        (Locale::Hi, "Text") => Some("पाठ"),
        (Locale::Ta, "Text") => Some("உரை"),
        (Locale::Ar, "Text") => Some("نص"),

        (Locale::Hi, "Add material") => Some("सामग्री जोड़ें"),
        (Locale::Ta, "Add material") => Some("பொருளைச் சேர்"),
        (Locale::Ar, "Add material") => Some("إضافة مادة"),

        (Locale::Hi, "Content") => Some("सामग्री"),
        (Locale::Ta, "Content") => Some("உள்ளடக்கம்"),
        (Locale::Ar, "Content") => Some("المحتوى"),

        (Locale::Hi, "Stock") => Some("स्टॉक"),
        (Locale::Ta, "Stock") => Some("இருப்பு"),
        (Locale::Ar, "Stock") => Some("المخزون"),

        (Locale::Hi, "Low stock only") => Some("केवल कम स्टॉक"),
        (Locale::Ta, "Low stock only") => Some("குறைந்த இருப்பு மட்டும்"),
        (Locale::Ar, "Low stock only") => Some("المخزون المنخفض فقط"),

        (Locale::Hi, "SKU") => Some("एसकेयू"),
        (Locale::Ta, "SKU") => Some("SKU"),
        (Locale::Ar, "SKU") => Some("رمز الصنف"),

        (Locale::Hi, "Location") => Some("स्थान"),
        (Locale::Ta, "Location") => Some("இடம்"),
        (Locale::Ar, "Location") => Some("الموقع"),

        (Locale::Hi, "Quantity") => Some("मात्रा"),
        (Locale::Ta, "Quantity") => Some("அளவு"),
        (Locale::Ar, "Quantity") => Some("الكمية"),

        (Locale::Hi, "Reorder level") => Some("पुनःऑर्डर स्तर"),
        (Locale::Ta, "Reorder level") => Some("மறுவரிசை அளவு"),
        (Locale::Ar, "Reorder level") => Some("حد إعادة الطلب"),

        (Locale::Hi, "Record movement") => Some("आवागमन दर्ज करें"),
        (Locale::Ta, "Record movement") => Some("இயக்கத்தைப் பதிவு"),
        (Locale::Ar, "Record movement") => Some("تسجيل حركة"),

        (Locale::Hi, "Item") => Some("वस्तु"),
        (Locale::Ta, "Item") => Some("பொருள்"),
        (Locale::Ar, "Item") => Some("الصنف"),

        (Locale::Hi, "Adjustment") => Some("समायोजन"),
        (Locale::Ta, "Adjustment") => Some("சரிசெய்தல்"),
        (Locale::Ar, "Adjustment") => Some("تسوية"),

        (Locale::Hi, "New item") => Some("नई वस्तु"),
        (Locale::Ta, "New item") => Some("புதிய பொருள்"),
        (Locale::Ar, "New item") => Some("صنف جديد"),

        (Locale::Hi, "Unit cost (paise)") => Some("इकाई लागत (पैसे)"),
        (Locale::Ta, "Unit cost (paise)") => Some("அலகு விலை (பைசா)"),
        (Locale::Ar, "Unit cost (paise)") => Some("تكلفة الوحدة (بيسة)"),

        (Locale::Hi, "Create item") => Some("वस्तु बनाएँ"),
        (Locale::Ta, "Create item") => Some("பொருளை உருவாக்கு"),
        (Locale::Ar, "Create item") => Some("إنشاء صنف"),

        (Locale::Hi, "Movements") => Some("आवागमन"),
        (Locale::Ta, "Movements") => Some("இயக்கங்கள்"),
        (Locale::Ar, "Movements") => Some("الحركات"),

        (Locale::Hi, "By") => Some("द्वारा"),
        (Locale::Ta, "By") => Some("மூலம்"),
        (Locale::Ar, "By") => Some("بواسطة"),

        (Locale::Hi, "Cash closing") => Some("नकद समापन"),
        (Locale::Ta, "Cash closing") => Some("பண இருப்பு மூடல்"),
        (Locale::Ar, "Cash closing") => Some("إقفال النقدية"),

        (Locale::Hi, "Counted (paise)") => Some("गणना राशि (पैसे)"),
        (Locale::Ta, "Counted (paise)") => Some("எண்ணியது (பைசா)"),
        (Locale::Ar, "Counted (paise)") => Some("المبلغ المعدود (بيسة)"),

        (Locale::Hi, "Notes") => Some("टिप्पणियाँ"),
        (Locale::Ta, "Notes") => Some("குறிப்புகள்"),
        (Locale::Ar, "Notes") => Some("ملاحظات"),

        (Locale::Hi, "Close cash day") => Some("नकद दिन बंद करें"),
        (Locale::Ta, "Close cash day") => Some("பண நாளை மூடு"),
        (Locale::Ar, "Close cash day") => Some("إقفال يوم النقدية"),

        (Locale::Hi, "Opening") => Some("प्रारंभिक"),
        (Locale::Ta, "Opening") => Some("தொடக்கம்"),
        (Locale::Ar, "Opening") => Some("الرصيد الافتتاحي"),

        (Locale::Hi, "Collections") => Some("वसूली"),
        (Locale::Ta, "Collections") => Some("வசூல்கள்"),
        (Locale::Ar, "Collections") => Some("التحصيلات"),

        (Locale::Hi, "Closing") => Some("समापन"),
        (Locale::Ta, "Closing") => Some("முடிவு"),
        (Locale::Ar, "Closing") => Some("الرصيد الختامي"),

        (Locale::Hi, "Variance") => Some("अंतर"),
        (Locale::Ta, "Variance") => Some("வேறுபாடு"),
        (Locale::Ar, "Variance") => Some("الفرق"),

        (Locale::Hi, "Templates") => Some("टेम्पलेट"),
        (Locale::Ta, "Templates") => Some("வார்ப்புருக்கள்"),
        (Locale::Ar, "Templates") => Some("القوالب"),

        (Locale::Hi, "Channel") => Some("चैनल"),
        (Locale::Ta, "Channel") => Some("சேனல்"),
        (Locale::Ar, "Channel") => Some("القناة"),

        (Locale::Hi, "Save template") => Some("टेम्पलेट सहेजें"),
        (Locale::Ta, "Save template") => Some("வார்ப்புருவைச் சேமி"),
        (Locale::Ar, "Save template") => Some("حفظ القالب"),

        (Locale::Hi, "Template") => Some("टेम्पलेट"),
        (Locale::Ta, "Template") => Some("வார்ப்புரு"),
        (Locale::Ar, "Template") => Some("القالب"),

        (Locale::Hi, "Recipient") => Some("प्राप्तकर्ता"),
        (Locale::Ta, "Recipient") => Some("பெறுநர்"),
        (Locale::Ar, "Recipient") => Some("المستلم"),

        (Locale::Hi, "Disable") => Some("अक्षम करें"),
        (Locale::Ta, "Disable") => Some("முடக்கு"),
        (Locale::Ar, "Disable") => Some("تعطيل"),

        (Locale::Hi, "Enable") => Some("सक्षम करें"),
        (Locale::Ta, "Enable") => Some("இயக்கு"),
        (Locale::Ar, "Enable") => Some("تفعيل"),

        (Locale::Hi, "active") => Some("सक्रिय"),
        (Locale::Ta, "active") => Some("இயங்கும்"),
        (Locale::Ar, "active") => Some("نشط"),

        (Locale::Hi, "inactive") => Some("निष्क्रिय"),
        (Locale::Ta, "inactive") => Some("இயங்காதது"),
        (Locale::Ar, "inactive") => Some("غير نشط"),

        (Locale::Hi, "Recent exports") => Some("हाल के निर्यात"),
        (Locale::Ta, "Recent exports") => Some("சமீபத்திய ஏற்றுமதிகள்"),
        (Locale::Ar, "Recent exports") => Some("التصديرات الأخيرة"),

        (Locale::Hi, "Every CSV, XLSX and PDF export is recorded here.") => {
            Some("प्रत्येक CSV, XLSX और PDF निर्यात यहाँ दर्ज होता है।")
        }
        (Locale::Ta, "Every CSV, XLSX and PDF export is recorded here.") => {
            Some("ஒவ்வொரு CSV, XLSX மற்றும் PDF ஏற்றுமதியும் இங்கே பதிவாகும்.")
        }
        (Locale::Ar, "Every CSV, XLSX and PDF export is recorded here.") => {
            Some("يُسجل كل تصدير CSV وXLSX وPDF هنا.")
        }

        (Locale::Hi, "Refresh") => Some("ताज़ा करें"),
        (Locale::Ta, "Refresh") => Some("புதுப்பி"),
        (Locale::Ar, "Refresh") => Some("تحديث"),

        (Locale::Hi, "Format") => Some("प्रारूप"),
        (Locale::Ta, "Format") => Some("வடிவம்"),
        (Locale::Ar, "Format") => Some("التنسيق"),

        (Locale::Hi, "Rows") => Some("पंक्तियाँ"),
        (Locale::Ta, "Rows") => Some("வரிசைகள்"),
        (Locale::Ar, "Rows") => Some("الصفوف"),

        (Locale::Hi, "Reset link") => Some("रीसेट लिंक"),
        (Locale::Ta, "Reset link") => Some("மீட்டமைப்பு இணைப்பு"),
        (Locale::Ar, "Reset link") => Some("رابط إعادة التعيين"),

        (Locale::Hi, "Password reset link") => Some("पासवर्ड रीसेट लिंक"),
        (Locale::Ta, "Password reset link") => Some("கடவுச்சொல் மீட்டமைப்பு இணைப்பு"),
        (Locale::Ar, "Password reset link") => Some("رابط إعادة تعيين كلمة المرور"),

        (Locale::Hi, "Share this link with the user; it expires in an hour and works once.") => {
            Some("यह लिंक उपयोगकर्ता के साथ साझा करें; यह एक घंटे में समाप्त होता है और एक बार काम करता है।")
        }
        (Locale::Ta, "Share this link with the user; it expires in an hour and works once.") => {
            Some(
                "இந்த இணைப்பை பயனருடன் பகிருங்கள்; ஒரு மணி நேரத்தில் காலாவதியாகும், ஒருமுறை மட்டும் வேலை செய்யும்.",
            )
        }
        (Locale::Ar, "Share this link with the user; it expires in an hour and works once.") => {
            Some("شارك هذا الرابط مع المستخدم؛ تنتهي صلاحيته بعد ساعة ويعمل مرة واحدة.")
        }

        (Locale::Hi, "Password updated") => Some("पासवर्ड अपडेट हुआ"),
        (Locale::Ta, "Password updated") => Some("கடவுச்சொல் புதுப்பிக்கப்பட்டது"),
        (Locale::Ar, "Password updated") => Some("تم تحديث كلمة المرور"),

        (Locale::Hi, "Sign in with your new password.") => Some("अपने नए पासवर्ड से साइन इन करें।"),
        (Locale::Ta, "Sign in with your new password.") => {
            Some("உங்கள் புதிய கடவுச்சொல்லுடன் உள்நுழையவும்.")
        }
        (Locale::Ar, "Sign in with your new password.") => Some("سجل الدخول بكلمة المرور الجديدة."),

        (Locale::Hi, "Choose a new password") => Some("नया पासवर्ड चुनें"),
        (Locale::Ta, "Choose a new password") => Some("புதிய கடவுச்சொல்லைத் தேர்ந்தெடு"),
        (Locale::Ar, "Choose a new password") => Some("اختر كلمة مرور جديدة"),

        (Locale::Hi, "Confirm password") => Some("पासवर्ड की पुष्टि करें"),
        (Locale::Ta, "Confirm password") => Some("கடவுச்சொல்லை உறுதிசெய்"),
        (Locale::Ar, "Confirm password") => Some("تأكيد كلمة المرور"),

        (Locale::Hi, "The passwords do not match") => Some("पासवर्ड मेल नहीं खाते"),
        (Locale::Ta, "The passwords do not match") => Some("கடவுச்சொற்கள் பொருந்தவில்லை"),
        (Locale::Ar, "The passwords do not match") => Some("كلمتا المرور غير متطابقتين"),

        (Locale::Hi, "Structures") => Some("संरचनाएँ"),
        (Locale::Ta, "Structures") => Some("கட்டமைப்புகள்"),
        (Locale::Ar, "Structures") => Some("الهياكل"),

        (Locale::Hi, "New fee structure") => Some("नई शुल्क संरचना"),
        (Locale::Ta, "New fee structure") => Some("புதிய கட்டண கட்டமைப்பு"),
        (Locale::Ar, "New fee structure") => Some("هيكل رسوم جديد"),

        (Locale::Hi, "Programme") => Some("कार्यक्रम"),
        (Locale::Ta, "Programme") => Some("திட்டம்"),
        (Locale::Ar, "Programme") => Some("البرنامج"),

        (Locale::Hi, "Components") => Some("घटक"),
        (Locale::Ta, "Components") => Some("கூறுகள்"),
        (Locale::Ar, "Components") => Some("المكونات"),

        (Locale::Hi, "One per line: Name = amount in paise") => {
            Some("प्रति पंक्ति एक: नाम = पैसे में राशि")
        }
        (Locale::Ta, "One per line: Name = amount in paise") => {
            Some("ஒரு வரிக்கு ஒன்று: பெயர் = பைசாவில் தொகை")
        }
        (Locale::Ar, "One per line: Name = amount in paise") => {
            Some("واحد في كل سطر: الاسم = المبلغ بالبيسة")
        }

        (Locale::Hi, "Create structure") => Some("संरचना बनाएँ"),
        (Locale::Ta, "Create structure") => Some("கட்டமைப்பை உருவாக்கு"),
        (Locale::Ar, "Create structure") => Some("إنشاء هيكل"),

        (Locale::Hi, "Fee structures") => Some("शुल्क संरचनाएँ"),
        (Locale::Ta, "Fee structures") => Some("கட்டண கட்டமைப்புகள்"),
        (Locale::Ar, "Fee structures") => Some("هياكل الرسوم"),

        (Locale::Hi, "Invoice due date") => Some("चालान देय तिथि"),
        (Locale::Ta, "Invoice due date") => Some("விலைப்பட்டியல் கடைசி தேதி"),
        (Locale::Ar, "Invoice due date") => Some("تاريخ استحقاق الفاتورة"),

        (Locale::Hi, "Generate invoices") => Some("चालान बनाएँ"),
        (Locale::Ta, "Generate invoices") => Some("விலைப்பட்டியல்களை உருவாக்கு"),
        (Locale::Ar, "Generate invoices") => Some("إنشاء الفواتير"),

        (Locale::Hi, "All programmes") => Some("सभी कार्यक्रम"),
        (Locale::Ta, "All programmes") => Some("அனைத்து திட்டங்கள்"),
        (Locale::Ar, "All programmes") => Some("كل البرامج"),

        (Locale::Hi, "Grading scales") => Some("श्रेणी पैमाने"),
        (Locale::Ta, "Grading scales") => Some("தர அளவுகள்"),
        (Locale::Ar, "Grading scales") => Some("مقاييس الدرجات"),

        (Locale::Hi, "Bands") => Some("श्रेणी बैंड"),
        (Locale::Ta, "Bands") => Some("பட்டைகள்"),
        (Locale::Ar, "Bands") => Some("النطاقات"),

        (Locale::Hi, "One per line: Grade = min-max percent") => {
            Some("प्रति पंक्ति एक: श्रेणी = न्यूनतम-अधिकतम प्रतिशत")
        }
        (Locale::Ta, "One per line: Grade = min-max percent") => {
            Some("ஒரு வரிக்கு ஒன்று: தரம் = குறைந்தபட்ச-அதிகபட்ச சதவீதம்")
        }
        (Locale::Ar, "One per line: Grade = min-max percent") => {
            Some("واحد في كل سطر: الدرجة = الحد الأدنى-الأقصى نسبة مئوية")
        }

        (Locale::Hi, "Create grading scale") => Some("श्रेणी पैमाना बनाएँ"),
        (Locale::Ta, "Create grading scale") => Some("தர அளவை உருவாக்கு"),
        (Locale::Ar, "Create grading scale") => Some("إنشاء مقياس درجات"),

        (Locale::Hi, "Default") => Some("डिफ़ॉल्ट"),
        (Locale::Ta, "Default") => Some("இயல்புநிலை"),
        (Locale::Ar, "Default") => Some("افتراضي"),

        (Locale::Hi, "Set default") => Some("डिफ़ॉल्ट बनाएँ"),
        (Locale::Ta, "Set default") => Some("இயல்புநிலையாக்கு"),
        (Locale::Ar, "Set default") => Some("تعيين كافتراضي"),

        (Locale::Hi, "Exam schemes") => Some("परीक्षा योजनाएँ"),
        (Locale::Ta, "Exam schemes") => Some("தேர்வு திட்டங்கள்"),
        (Locale::Ar, "Exam schemes") => Some("خطط الاختبارات"),

        (Locale::Hi, "Pass percent") => Some("उत्तीर्ण प्रतिशत"),
        (Locale::Ta, "Pass percent") => Some("தேர்ச்சி சதவீதம்"),
        (Locale::Ar, "Pass percent") => Some("نسبة النجاح"),

        (Locale::Hi, "Create scheme") => Some("योजना बनाएँ"),
        (Locale::Ta, "Create scheme") => Some("திட்டத்தை உருவாக்கு"),
        (Locale::Ar, "Create scheme") => Some("إنشاء خطة"),

        (Locale::Hi, "One per line: Name = weight percent") => {
            Some("प्रति पंक्ति एक: नाम = भार प्रतिशत")
        }
        (Locale::Ta, "One per line: Name = weight percent") => {
            Some("ஒரு வரிக்கு ஒன்று: பெயர் = எடை சதவீதம்")
        }
        (Locale::Ar, "One per line: Name = weight percent") => {
            Some("واحد في كل سطر: الاسم = ن��بة الوزن")
        }

        (Locale::Hi, "Revaluations") => Some("पुनर्मूल्यांकन"),
        (Locale::Ta, "Revaluations") => Some("மறுமதிப்பீடுகள்"),
        (Locale::Ar, "Revaluations") => Some("إعادة التقييم"),

        (Locale::Hi, "Fee (paise)") => Some("शुल्क (पैसे)"),
        (Locale::Ta, "Fee (paise)") => Some("கட்டணம் (பைசா)"),
        (Locale::Ar, "Fee (paise)") => Some("الرسم (بيسة)"),

        (Locale::Hi, "Request revaluation") => Some("पुनर्मूल्यांकन अनुरोध"),
        (Locale::Ta, "Request revaluation") => Some("மறுமதிப்பீட்டைக் கோரு"),
        (Locale::Ar, "Request revaluation") => Some("طلب إعادة تقييم"),

        (Locale::Hi, "Revised percent") => Some("संशोधित प्रतिशत"),
        (Locale::Ta, "Revised percent") => Some("திருத்தப்பட்ட சதவீதம்"),
        (Locale::Ar, "Revised percent") => Some("النسبة المراجعة"),

        (Locale::Hi, "Revise") => Some("संशोधित करें"),
        (Locale::Ta, "Revise") => Some("திருத்து"),
        (Locale::Ar, "Revise") => Some("مراجعة"),

        (Locale::Hi, "Original") => Some("मूल"),
        (Locale::Ta, "Original") => Some("அசல்"),
        (Locale::Ar, "Original") => Some("الأصلي"),

        (Locale::Hi, "Revised") => Some("संशोधित"),
        (Locale::Ta, "Revised") => Some("திருத்தப்பட்டது"),
        (Locale::Ar, "Revised") => Some("المراجع"),

        (Locale::Hi, "Issued documents") => Some("जारी दस्तावेज़"),
        (Locale::Ta, "Issued documents") => Some("வழங்கப்பட்ட ஆவணங்கள்"),
        (Locale::Ar, "Issued documents") => Some("المستندات الصادرة"),

        (Locale::Hi, "File") => Some("फ़ाइल"),
        (Locale::Ta, "File") => Some("கோப்பு"),
        (Locale::Ar, "File") => Some("الملف"),

        (Locale::Hi, "Size") => Some("आकार"),
        (Locale::Ta, "Size") => Some("அளவு"),
        (Locale::Ar, "Size") => Some("الحجم"),

        (Locale::Hi, "Download") => Some("डाउनलोड"),
        (Locale::Ta, "Download") => Some("பதிவிறக்கு"),
        (Locale::Ar, "Download") => Some("تنزيل"),

        (Locale::Hi, "Documents") => Some("दस्तावेज़"),
        (Locale::Ta, "Documents") => Some("ஆவணங்கள்"),
        (Locale::Ar, "Documents") => Some("المستندات"),

        (Locale::Hi, "Applicant documents") => Some("आवेदक दस्तावेज़"),
        (Locale::Ta, "Applicant documents") => Some("விண்ணப்பதாரர் ஆவணங்கள்"),
        (Locale::Ar, "Applicant documents") => Some("مستندات المتقدم"),

        (Locale::Hi, "Verify") => Some("सत्यापित करें"),
        (Locale::Ta, "Verify") => Some("சரிபார்"),
        (Locale::Ar, "Verify") => Some("تحقق"),

        (Locale::Hi, "Feedback") => Some("प्रतिक्रिया"),
        (Locale::Ta, "Feedback") => Some("கருத்து"),
        (Locale::Ar, "Feedback") => Some("الملاحظات"),

        (Locale::Hi, "Grading scale") => Some("श्रेणी पैमाना"),
        (Locale::Ta, "Grading scale") => Some("தர அளவு"),
        (Locale::Ar, "Grading scale") => Some("مقياس الدرجات"),

        (Locale::Hi, "Unit") => Some("इकाई"),
        (Locale::Ta, "Unit") => Some("அலகு"),
        (Locale::Ar, "Unit") => Some("الوحدة"),

        (Locale::Hi, "Impersonate") => Some("प्रतिरूपण करें"),
        (Locale::Ta, "Impersonate") => Some("பயனராக உள்நுழை"),
        (Locale::Ar, "Impersonate") => Some("انتحال شخصية"),

        (Locale::Hi, "Viewing as") => Some("इस रूप में देख रहे हैं:"),
        (Locale::Ta, "Viewing as") => Some("இவராகப் பார்க்கிறீர்கள்:"),
        (Locale::Ar, "Viewing as") => Some("تشاهد بصفتك"),

        (Locale::Hi, "Return to your account") => Some("अपने खाते पर लौटें"),
        (Locale::Ta, "Return to your account") => Some("உங்கள் கணக்குக்குத் திரும்பு"),
        (Locale::Ar, "Return to your account") => Some("العودة إلى حسابك"),

        (Locale::Hi, "Transcript") => Some("अंकतालिका"),
        (Locale::Ta, "Transcript") => Some("மதிப்பெண் பட்டியல்"),
        (Locale::Ar, "Transcript") => Some("كشف الدرجات"),

        (Locale::Hi, "Seat matrix") => Some("सीट मैट्रिक्स"),
        (Locale::Ta, "Seat matrix") => Some("இருக்கை அட்டவணை"),
        (Locale::Ar, "Seat matrix") => Some("مصفوفة المقاعد"),

        (Locale::Hi, "Total seats") => Some("कुल सीटें"),
        (Locale::Ta, "Total seats") => Some("மொத்த இருக்கைகள்"),
        (Locale::Ar, "Total seats") => Some("إجمالي المقاعد"),

        (Locale::Hi, "Seats") => Some("सीटें"),
        (Locale::Ta, "Seats") => Some("இருக்கைகள்"),
        (Locale::Ar, "Seats") => Some("المقاعد"),

        (Locale::Hi, "Offered") => Some("प्रस्तावित"),
        (Locale::Ta, "Offered") => Some("வழங்கப்பட்டது"),
        (Locale::Ar, "Offered") => Some("المعروض"),

        (Locale::Hi, "Remaining") => Some("शेष"),
        (Locale::Ta, "Remaining") => Some("மீதம்"),
        (Locale::Ar, "Remaining") => Some("المتبقي"),

        (Locale::Hi, "Save seat matrix") => Some("सीट मैट्रिक्स सहेजें"),
        (Locale::Ta, "Save seat matrix") => Some("இருக்கை அட்டவணையைச் சேமி"),
        (Locale::Ar, "Save seat matrix") => Some("حفظ مصفوفة المقاعد"),

        (Locale::Hi, "Leave balances") => Some("अवकाश शेष"),
        (Locale::Ta, "Leave balances") => Some("விடுப்பு இருப்புகள்"),
        (Locale::Ar, "Leave balances") => Some("أرصدة الإجازات"),

        (Locale::Hi, "Balances count approved and pending leave for this year.") => {
            Some("शेष इस वर्ष की स्वीकृत और लंबित छुट्टियाँ गिनते हैं।")
        }
        (Locale::Ta, "Balances count approved and pending leave for this year.") => {
            Some("இருப்புகள் இந்த ஆண்டின் அனுமதிக்கப்பட்ட மற்றும் நிலுவையில் உள்ள விடுப்பைக் கணக்கிடும்.")
        }
        (Locale::Ar, "Balances count approved and pending leave for this year.") => {
            Some("تحسب الأرصدة الإجازات المعتمدة والمعلقة لهذا العام.")
        }

        (Locale::Hi, "Quota") => Some("कोटा"),
        (Locale::Ta, "Quota") => Some("ஒதுக்கீடு"),
        (Locale::Ar, "Quota") => Some("الحصة"),

        (Locale::Hi, "Approved") => Some("स्वीकृत"),
        (Locale::Ta, "Approved") => Some("அனுமதிக்கப்பட்டது"),
        (Locale::Ar, "Approved") => Some("معتمد"),

        (Locale::Hi, "Pending") => Some("लंबित"),
        (Locale::Ta, "Pending") => Some("நிலுவையில்"),
        (Locale::Ar, "Pending") => Some("معلق"),

        (Locale::Hi, "Unlimited") => Some("असीमित"),
        (Locale::Ta, "Unlimited") => Some("வரம்பற்றது"),
        (Locale::Ar, "Unlimited") => Some("غير محدود"),

        (Locale::Hi, "Library card") => Some("पुस्तकालय कार्ड"),
        (Locale::Ta, "Library card") => Some("நூலக அட்டை"),
        (Locale::Ar, "Library card") => Some("بطاقة المكتبة"),

        (Locale::Hi, "Privacy and consent") => Some("गोपनीयता और सहमति"),
        (Locale::Ta, "Privacy and consent") => Some("தனியுரிமை மற்றும் ஒப்புதல்"),
        (Locale::Ar, "Privacy and consent") => Some("الخصوصية والموافقة"),

        (Locale::Hi, "Data processing") => Some("डेटा प्रसंस्करण"),
        (Locale::Ta, "Data processing") => Some("தரவு செயலாக்கம்"),
        (Locale::Ar, "Data processing") => Some("معالجة البيانات"),

        (Locale::Hi, "Photo use") => Some("फ़ोटो उपयोग"),
        (Locale::Ta, "Photo use") => Some("புகைப்பட பயன்பாடு"),
        (Locale::Ar, "Photo use") => Some("استخدام الصورة"),

        (Locale::Hi, "Communication") => Some("संचार"),
        (Locale::Ta, "Communication") => Some("தொடர்பு"),
        (Locale::Ar, "Communication") => Some("التواصل"),

        (Locale::Hi, "Third-party sharing") => Some("तृतीय-पक्ष साझा करना"),
        (Locale::Ta, "Third-party sharing") => Some("மூன்றாம் தரப்பு பகிர்வு"),
        (Locale::Ar, "Third-party sharing") => Some("مشاركة مع أطراف ثالثة"),

        (Locale::Hi, "Granted") => Some("स्वीकृत"),
        (Locale::Ta, "Granted") => Some("வழங்கப்பட்டது"),
        (Locale::Ar, "Granted") => Some("ممنوح"),

        (Locale::Hi, "Withheld") => Some("अस्वीकृत"),
        (Locale::Ta, "Withheld") => Some("மறுக்கப்பட்டது"),
        (Locale::Ar, "Withheld") => Some("محجوب"),

        (Locale::Hi, "Record consent") => Some("सहमति दर्ज करें"),
        (Locale::Ta, "Record consent") => Some("ஒப்புதலைப் பதிவு"),
        (Locale::Ar, "Record consent") => Some("تسجيل الموافقة"),

        (Locale::Hi, "Export personal data") => Some("व्यक्तिगत डेटा निर्यात करें"),
        (Locale::Ta, "Export personal data") => Some("தனிப்பட்ட தரவை ஏற்றுமதி"),
        (Locale::Ar, "Export personal data") => Some("تصدير البيانات الشخصية"),

        (Locale::Hi, "Download JSON") => Some("JSON डाउनलोड करें"),
        (Locale::Ta, "Download JSON") => Some("JSON பதிவிறக்கு"),
        (Locale::Ar, "Download JSON") => Some("تنزيل JSON"),

        (Locale::Hi, "Retention days") => Some("प्रतिधारण दिन"),
        (Locale::Ta, "Retention days") => Some("தக்கவைப்பு நாட்கள்"),
        (Locale::Ar, "Retention days") => Some("أيام الاحتفاظ"),

        (Locale::Hi, "Purge deleted records") => Some("हटाए गए रिकॉर्ड साफ़ करें"),
        (Locale::Ta, "Purge deleted records") => Some("நீக்கப்பட்ட பதிவுகளை அழி"),
        (Locale::Ar, "Purge deleted records") => Some("محو السجلات المحذوفة"),

        (Locale::Hi, "Library catalogue") => Some("पुस्तकालय सूची"),
        (Locale::Ta, "Library catalogue") => Some("நூலக அட்டவணை"),
        (Locale::Ar, "Library catalogue") => Some("فهرس المكتبة"),

        (Locale::Hi, "Search the public catalogue by title, author or ISBN.") => {
            Some("शीर्षक, लेखक या ISBN से सार्वजनिक सूची खोजें।")
        }
        (Locale::Ta, "Search the public catalogue by title, author or ISBN.") => {
            Some("தலைப்பு, ஆசிரியர் அல்லது ISBN மூலம் பொது அட்டவணையைத் தேடுங்கள்.")
        }
        (Locale::Ar, "Search the public catalogue by title, author or ISBN.") => {
            Some("ابحث في الفهرس العام بالعنوان أو المؤلف أو ISBN.")
        }

        (Locale::Hi, "Search catalogue") => Some("सूची खोजें"),
        (Locale::Ta, "Search catalogue") => Some("அட்டவணையைத் தேடு"),
        (Locale::Ar, "Search catalogue") => Some("البحث في الفهرس"),

        (Locale::Hi, "No books found") => Some("कोई पुस्तक नहीं मिली"),
        (Locale::Ta, "No books found") => Some("புத்தகங்கள் இல்லை"),
        (Locale::Ar, "No books found") => Some("لا توجد كتب"),

        (Locale::Hi, "Enrolment") => Some("नामांकन"),
        (Locale::Ta, "Enrolment") => Some("சேர்க்கை"),
        (Locale::Ar, "Enrolment") => Some("التسجيل"),

        (Locale::Hi, "Unchanged") => Some("अपरिवर्तित"),
        (Locale::Ta, "Unchanged") => Some("மாற்றமில்லை"),
        (Locale::Ar, "Unchanged") => Some("دون تغيير"),

        (Locale::Hi, "Promote to section") => Some("अनुभाग में प्रोन्नत करें"),
        (Locale::Ta, "Promote to section") => Some("பிரிவுக்கு உயர்த்து"),
        (Locale::Ar, "Promote to section") => Some("ترقية إلى القسم"),

        (Locale::Hi, "Transfer") => Some("स्थानांतरण"),
        (Locale::Ta, "Transfer") => Some("மாற்று"),
        (Locale::Ar, "Transfer") => Some("نقل"),

        (Locale::Hi, "Supporting documents") => Some("सहायक दस्तावेज़"),
        (Locale::Ta, "Supporting documents") => Some("துணை ஆவணங்கள்"),
        (Locale::Ar, "Supporting documents") => Some("المستندات الداعمة"),

        (Locale::Hi, "Document kind") => Some("दस्तावेज़ प्रकार"),
        (Locale::Ta, "Document kind") => Some("ஆவண வகை"),
        (Locale::Ar, "Document kind") => Some("نوع المستند"),

        (Locale::Hi, "PDF, PNG or JPEG, up to 1 MB") => Some("PDF, PNG या JPEG, अधिकतम 1 MB"),
        (Locale::Ta, "PDF, PNG or JPEG, up to 1 MB") => Some("PDF, PNG அல்லது JPEG, அதிகபட்சம் 1 MB"),
        (Locale::Ar, "PDF, PNG or JPEG, up to 1 MB") => {
            Some("PDF أو PNG أو JPEG، بحد أقصى 1 ميغابايت")
        }

        (Locale::Hi, "Upload document") => Some("दस्तावेज़ अपलोड करें"),
        (Locale::Ta, "Upload document") => Some("ஆவணத்தைப் பதிவேற்று"),
        (Locale::Ar, "Upload document") => Some("رفع المستند"),

        (Locale::Hi, "Document") => Some("दस्तावेज़"),
        (Locale::Ta, "Document") => Some("ஆவணம்"),
        (Locale::Ar, "Document") => Some("المستند"),

        (Locale::Hi, "Application form fields") => Some("आवेदन फॉर्म फ़ील्ड"),
        (Locale::Ta, "Application form fields") => Some("விண்ணப்ப படிவ புலங்கள்"),
        (Locale::Ar, "Application form fields") => Some("حقول نموذج الطلب"),

        (Locale::Hi, "The public application form has no extra fields yet.") => {
            Some("सार्वजनिक आवेदन फॉर्म में अभी कोई अतिरिक्त फ़ील्ड नहीं है।")
        }
        (Locale::Ta, "The public application form has no extra fields yet.") => {
            Some("பொது விண்ணப்ப படிவத்தில் இன்னும் கூடுதல் புலங்கள் இல்லை.")
        }
        (Locale::Ar, "The public application form has no extra fields yet.") => {
            Some("لا توجد حقول إضافية في نموذج الطلب العام بعد.")
        }

        (Locale::Hi, "Field") => Some("फ़ील्ड"),
        (Locale::Ta, "Field") => Some("புலம்"),
        (Locale::Ar, "Field") => Some("حقل"),

        (Locale::Hi, "Type") => Some("प्रकार"),
        (Locale::Ta, "Type") => Some("வகை"),
        (Locale::Ar, "Type") => Some("النوع"),

        (Locale::Hi, "Required") => Some("आवश्यक"),
        (Locale::Ta, "Required") => Some("கட்டாயம��"),
        (Locale::Ar, "Required") => Some("مطلوب"),

        (Locale::Hi, "Active") => Some("सक्रिय"),
        (Locale::Ta, "Active") => Some("செயலில்"),
        (Locale::Ar, "Active") => Some("نشط"),

        (Locale::Hi, "Edit") => Some("संपादित करें"),
        (Locale::Ta, "Edit") => Some("திருத்து"),
        (Locale::Ar, "Edit") => Some("تحرير"),

        (Locale::Hi, "Deactivate") => Some("निष्क्रिय करें"),
        (Locale::Ta, "Deactivate") => Some("செயலிழக்கச் செய்"),
        (Locale::Ar, "Deactivate") => Some("إلغاء التنشيط"),

        (Locale::Hi, "Activate") => Some("सक्रिय करें"),
        (Locale::Ta, "Activate") => Some("செயல்படுத்து"),
        (Locale::Ar, "Activate") => Some("تنشيط"),

        (Locale::Hi, "Key") => Some("कुंजी"),
        (Locale::Ta, "Key") => Some("விசை"),
        (Locale::Ar, "Key") => Some("المفتاح"),

        (Locale::Hi, "lowercase_letters_and_underscores") => Some("छोटे अक्षर और अंडरस्कोर"),
        (Locale::Ta, "lowercase_letters_and_underscores") => Some("சிறிய எழுத்துகள் மற்றும் அடிக்கோடு"),
        (Locale::Ar, "lowercase_letters_and_underscores") => Some("أحرف صغيرة وشرطات سفلية"),

        (Locale::Hi, "Label") => Some("लेबल"),
        (Locale::Ta, "Label") => Some("லேபிள்"),
        (Locale::Ar, "Label") => Some("التسمية"),

        (Locale::Hi, "Order") => Some("क्रम"),
        (Locale::Ta, "Order") => Some("வரிசை"),
        (Locale::Ar, "Order") => Some("الترتيب"),

        (Locale::Hi, "Options") => Some("विकल्प"),
        (Locale::Ta, "Options") => Some("விருப்பங்கள்"),
        (Locale::Ar, "Options") => Some("الخيارات"),

        (Locale::Hi, "Comma separated, for choice fields") => {
            Some("अल्पविराम से अलग, विकल्प फ़ील्ड के लिए")
        }
        (Locale::Ta, "Comma separated, for choice fields") => {
            Some("காற்புள்ளியால் பிரிக்கப்பட்டது, தேர்வு புலங்களுக்கு")
        }
        (Locale::Ar, "Comma separated, for choice fields") => Some("مفصولة بفواصل، لحقول الاختيار"),

        (Locale::Hi, "New field") => Some("नई फ़ील्ड"),
        (Locale::Ta, "New field") => Some("புதிய புலம்"),
        (Locale::Ar, "New field") => Some("حقل جديد"),

        (Locale::Hi, "Update field") => Some("फ़ील्ड अपडेट करें"),
        (Locale::Ta, "Update field") => Some("புலத்தைப் புதுப்பி"),
        (Locale::Ar, "Update field") => Some("تحديث الحقل"),

        (Locale::Hi, "Add field") => Some("फ़ील्ड जोड़ें"),
        (Locale::Ta, "Add field") => Some("புலத்தைச் சேர்"),
        (Locale::Ar, "Add field") => Some("إضافة حقل"),

        (Locale::Hi, "Add") => Some("जोड़ें"),
        (Locale::Ta, "Add") => Some("சேர்"),
        (Locale::Ar, "Add") => Some("إضافة"),

        (Locale::Hi, "All statuses") => Some("सभी स्थितियाँ"),
        (Locale::Ta, "All statuses") => Some("அனைத்து நிலைகள்"),
        (Locale::Ar, "All statuses") => Some("كل الحالات"),

        (Locale::Hi, "Assign faculty") => Some("फैकल्टी असाइन करें"),
        (Locale::Ta, "Assign faculty") => Some("பேராசிரியரை ஒதுக்கு"),
        (Locale::Ar, "Assign faculty") => Some("إسناد عضو هيئة التدريس"),

        (Locale::Hi, "Assign papers") => Some("पेपर असाइन करें"),
        (Locale::Ta, "Assign papers") => Some("தாள்களை ஒதுக்கு"),
        (Locale::Ar, "Assign papers") => Some("إسناد الأوراق"),

        (Locale::Hi, "Assigned") => Some("असाइन किया गया"),
        (Locale::Ta, "Assigned") => Some("ஒதுக்கப்பட்��து"),
        (Locale::Ar, "Assigned") => Some("مسند"),

        (Locale::Hi, "Board manager") => Some("बोर्ड प्रबंधक"),
        (Locale::Ta, "Board manager") => Some("வாரிய மேலாளர்"),
        (Locale::Ar, "Board manager") => Some("مدير اللجنة"),

        (Locale::Hi, "Cancelled") => Some("रद्द"),
        (Locale::Ta, "Cancelled") => Some("ரத்து செய்யப்பட்டது"),
        (Locale::Ar, "Cancelled") => Some("ملغى"),

        (Locale::Hi, "Changes completed") => Some("बदलाव पूरे"),
        (Locale::Ta, "Changes completed") => Some("மாற்றங்கள் முடிந்தன"),
        (Locale::Ar, "Changes completed") => Some("اكتملت التغييرات"),

        (Locale::Hi, "Complete") => Some("पूरा करें"),
        (Locale::Ta, "Complete") => Some("முடி"),
        (Locale::Ar, "Complete") => Some("إكمال"),

        (Locale::Hi, "Completed") => Some("पूरा हुआ"),
        (Locale::Ta, "Completed") => Some("முடிந்தது"),
        (Locale::Ar, "Completed") => Some("مكتمل"),

        (Locale::Hi, "Confirm") => Some("पुष्टि करें"),
        (Locale::Ta, "Confirm") => Some("உறுதி செய்"),
        (Locale::Ar, "Confirm") => Some("تأكيد"),

        (Locale::Hi, "Deadline") => Some("अंतिम तिथि"),
        (Locale::Ta, "Deadline") => Some("காலக்கெடு"),
        (Locale::Ar, "Deadline") => Some("الموعد النهائي"),

        (Locale::Hi, "Degree") => Some("डिग्री"),
        (Locale::Ta, "Degree") => Some("பட்டம்"),
        (Locale::Ar, "Degree") => Some("الدرجة"),

        (Locale::Hi, "Department") => Some("विभाग"),
        (Locale::Ta, "Department") => Some("துறை"),
        (Locale::Ar, "Department") => Some("القسم"),

        (Locale::Hi, "Even") => Some("सम"),
        (Locale::Ta, "Even") => Some("இரட்டை"),
        (Locale::Ar, "Even") => Some("زوجي"),

        (Locale::Hi, "Exam session") => Some("परीक्षा सत्र"),
        (Locale::Ta, "Exam session") => Some("தேர்வு அமர்வு"),
        (Locale::Ar, "Exam session") => Some("دورة الامتحان"),

        (Locale::Hi, "Expert selection") => Some("विशेषज्ञ चयन"),
        (Locale::Ta, "Expert selection") => Some("நிபுணர் தேர்வு"),
        (Locale::Ar, "Expert selection") => Some("اختيار الخبراء"),

        (Locale::Hi, "Experts") => Some("विशेषज्ञ"),
        (Locale::Ta, "Experts") => Some("நிபுணர்கள்"),
        (Locale::Ar, "Experts") => Some("الخبراء"),

        (Locale::Hi, "Faculty can upload papers") => Some("फैकल्टी पेपर अपलोड कर सकते हैं"),
        (Locale::Ta, "Faculty can upload papers") => Some("பேராசிரியர்கள் தாள்களைப் பதிவேற்றலாம்"),
        (Locale::Ar, "Faculty can upload papers") => Some("يمكن لهيئة التدريس رفع الأوراق"),

        (Locale::Hi, "In scrutiny") => Some("समीक्षा में"),
        (Locale::Ta, "In scrutiny") => Some("சோதனையில்"),
        (Locale::Ar, "In scrutiny") => Some("قيد التدقيق"),

        (Locale::Hi, "Lock panel") => Some("पैनल लॉक करें"),
        (Locale::Ta, "Lock panel") => Some("குழுவைப் பூட்டு"),
        (Locale::Ar, "Lock panel") => Some("قفل اللجنة"),

        (Locale::Hi, "Manager") => Some("प्रबंधक"),
        (Locale::Ta, "Manager") => Some("மேலாளர்"),
        (Locale::Ar, "Manager") => Some("المدير"),

        (Locale::Hi, "Mark complete") => Some("पूर्ण चिह्नित करें"),
        (Locale::Ta, "Mark complete") => Some("முடிந்ததாகக் குறி"),
        (Locale::Ar, "Mark complete") => Some("وضع علامة مكتمل"),

        (Locale::Hi, "Mark paper used") => Some("पेपर उपयोग चिह्नित करें"),
        (Locale::Ta, "Mark paper used") => Some("தாள் பயன்படுத்தப்பட்டதாகக் குறி"),
        (Locale::Ar, "Mark paper used") => Some("وضع علامة استخدام الورقة"),

        (Locale::Hi, "Mark used") => Some("उपयोग चिह्नित करें"),
        (Locale::Ta, "Mark used") => Some("பயன்படுத்தியதாகக் குறி"),
        (Locale::Ar, "Mark used") => Some("وضع علامة مستخدم"),

        (Locale::Hi, "My question papers") => Some("मेरे प्रश्न पत्र"),
        (Locale::Ta, "My question papers") => Some("எனது வினாத்தாள்கள்"),
        (Locale::Ar, "My question papers") => Some("أوراق أسئلتي"),

        (Locale::Hi, "Needed") => Some("आवश्यक"),
        (Locale::Ta, "Needed") => Some("தேவை"),
        (Locale::Ar, "Needed") => Some("مطلوب"),

        (Locale::Hi, "No papers are assigned to you.") => Some("आपको कोई पेपर असाइन नहीं है।"),
        (Locale::Ta, "No papers are assigned to you.") => Some("உங்களுக்கு எந்தத் தாளும் ஒதுக்கப்படவில்லை."),
        (Locale::Ar, "No papers are assigned to you.") => Some("لا توجد أوراق مسندة إليك."),

        (Locale::Hi, "No scrutiny tasks.") => Some("कोई समीक्षा कार्य नहीं।"),
        (Locale::Ta, "No scrutiny tasks.") => Some("சோதனை பணிகள் இல்லை."),
        (Locale::Ar, "No scrutiny tasks.") => Some("لا توجد مهام تدقيق."),

        (Locale::Hi, "Nominated") => Some("नामित"),
        (Locale::Ta, "Nominated") => Some("பரிந்துரைக்கப்பட்டது"),
        (Locale::Ar, "Nominated") => Some("مرشح"),

        (Locale::Hi, "Not needed") => Some("आवश्यक नहीं"),
        (Locale::Ta, "Not needed") => Some("தேவையில்லை"),
        (Locale::Ar, "Not needed") => Some("غير مطلوب"),

        (Locale::Hi, "Odd") => Some("विषम"),
        (Locale::Ta, "Odd") => Some("ஒற்றை"),
        (Locale::Ar, "Odd") => Some("فردي"),

        (Locale::Hi, "Paper assignments") => Some("पेपर असाइनमेंट"),
        (Locale::Ta, "Paper assignments") => Some("தாள் ஒதுக்கீடுகள்"),
        (Locale::Ar, "Paper assignments") => Some("إسنادات الأوراق"),

        (Locale::Hi, "Paper cycle") => Some("पेपर चक्र"),
        (Locale::Ta, "Paper cycle") => Some("தாள் சுழற்சி"),
        (Locale::Ar, "Paper cycle") => Some("دورة الأوراق"),

        (Locale::Hi, "Paper report") => Some("पेपर रिपोर्ट"),
        (Locale::Ta, "Paper report") => Some("தாள் அறிக்கை"),
        (Locale::Ar, "Paper report") => Some("تقرير الأوراق"),

        (Locale::Hi, "Question papers") => Some("प्रश्न पत्र"),
        (Locale::Ta, "Question papers") => Some("வினாத்தாள்கள்"),
        (Locale::Ar, "Question papers") => Some("أوراق الأسئلة"),

        (Locale::Hi, "Reference, subject or faculty…") => Some("संदर्भ, विषय या फैकल्टी…"),
        (Locale::Ta, "Reference, subject or faculty…") => Some("குறிப்பு, பாடம் அல்லது பேராசிரியர்…"),
        (Locale::Ar, "Reference, subject or faculty…") => {
            Some("المرجع أو المادة أو عضو هيئة التدريس…")
        }

        (Locale::Hi, "Regulation") => Some("विनियम"),
        (Locale::Ta, "Regulation") => Some("ஒழுங்குமுறை"),
        (Locale::Ar, "Regulation") => Some("اللائحة"),

        (Locale::Hi, "Save file") => Some("फ़ाइल सहेजें"),
        (Locale::Ta, "Save file") => Some("கோப்பைச் சேமி"),
        (Locale::Ar, "Save file") => Some("حفظ الملف"),

        (Locale::Hi, "Save selection") => Some("चयन सहेजें"),
        (Locale::Ta, "Save selection") => Some("தேர்வைச் சேமி"),
        (Locale::Ar, "Save selection") => Some("حفظ الاختيار"),

        (Locale::Hi, "Save settings") => Some("सेटिंग्स सहेजें"),
        (Locale::Ta, "Save settings") => Some("அமைப்புகளைச் சேமி"),
        (Locale::Ar, "Save settings") => Some("حفظ الإعدادات"),

        (Locale::Hi, "Scrutiny") => Some("समीक्षा"),
        (Locale::Ta, "Scrutiny") => Some("சோதனை"),
        (Locale::Ar, "Scrutiny") => Some("التدقيق"),

        (Locale::Hi, "Semester") => Some("सेमेस्टर"),
        (Locale::Ta, "Semester") => Some("பருவம்"),
        (Locale::Ar, "Semester") => Some("الفصل الدراسي"),

        (Locale::Hi, "Send for scrutiny") => Some("समीक्षा के लिए भेजें"),
        (Locale::Ta, "Send for scrutiny") => Some("சோதனைக்கு அனுப்பு"),
        (Locale::Ar, "Send for scrutiny") => Some("إرسال للتدقيق"),

        (Locale::Hi, "Special assignment") => Some("विशेष असाइनमेंट"),
        (Locale::Ta, "Special assignment") => Some("சிறப்பு ஒதுக்கீடு"),
        (Locale::Ar, "Special assignment") => Some("إسناد خاص"),

        (Locale::Hi, "Subject allocation") => Some("विषय आवंटन"),
        (Locale::Ta, "Subject allocation") => Some("பாட ஒதுக்கீடு"),
        (Locale::Ar, "Subject allocation") => Some("تخصيص المواد"),

        (Locale::Hi, "Unlock") => Some("अनलॉक करें"),
        (Locale::Ta, "Unlock") => Some("திற"),
        (Locale::Ar, "Unlock") => Some("إلغاء القفل"),

        (Locale::Hi, "Unused") => Some("अप्रयुक्त"),
        (Locale::Ta, "Unused") => Some("பயன்படுத்தப்படாதது"),
        (Locale::Ar, "Unused") => Some("غير مستخدم"),

        (Locale::Hi, "Update existing") => Some("मौजूदा अपडेट करें"),
        (Locale::Ta, "Update existing") => Some("உள்ளதைப் புதுப்பி"),
        (Locale::Ar, "Update existing") => Some("تحديث الموجود"),

        (Locale::Hi, "Upload") => Some("अपलोड करें"),
        (Locale::Ta, "Upload") => Some("பதிவேற்று"),
        (Locale::Ar, "Upload") => Some("رفع"),

        (Locale::Hi, "Upload paper") => Some("पेपर अपलोड करें"),
        (Locale::Ta, "Upload paper") => Some("தாளைப் பதிவேற்று"),
        (Locale::Ar, "Upload paper") => Some("رفع الورقة"),

        (Locale::Hi, "Upload revision") => Some("संशोधन अपलोड करें"),
        (Locale::Ta, "Upload revision") => Some("திருத்தத்தைப் பதிவேற்று"),
        (Locale::Ar, "Upload revision") => Some("رفع المراجعة"),

        (Locale::Hi, "Upload the paper (DOCX or PDF, up to 10 MB)") => {
            Some("पेपर अपलोड करें (DOCX या PDF, अधिकतम 10 MB)")
        }
        (Locale::Ta, "Upload the paper (DOCX or PDF, up to 10 MB)") => {
            Some("தாளைப் பதிவேற்று (DOCX அல்லது PDF, அதிகபட்சம் 10 MB)")
        }
        (Locale::Ar, "Upload the paper (DOCX or PDF, up to 10 MB)") => {
            Some("ارفع الورقة (DOCX أو PDF، بحد أقصى 10 ميغابايت)")
        }

        (Locale::Hi, "Upload the scrutinized revision (DOCX or PDF, up to 10 MB)") => {
            Some("समीक्षित संशोधन अपलोड करें (DOCX या PDF, अधिकतम 10 MB)")
        }
        (Locale::Ta, "Upload the scrutinized revision (DOCX or PDF, up to 10 MB)") => {
            Some("சோதனை செய்யப்பட்ட திருத்தத்தைப் பதிவேற்று (DOCX அல்லது PDF, அதிகபட்சம் 10 MB)")
        }
        (Locale::Ar, "Upload the scrutinized revision (DOCX or PDF, up to 10 MB)") => {
            Some("ارفع المراجعة المدققة (DOCX أو PDF، بحد أقصى 10 ميغابايت)")
        }

        (Locale::Hi, "Uploaded") => Some("अपलोड किया गया"),
        (Locale::Ta, "Uploaded") => Some("பதிவேற்றப்பட்டது"),
        (Locale::Ar, "Uploaded") => Some("مرفوع"),

        (Locale::Hi, "Uploads closed") => Some("अपलोड बंद"),
        (Locale::Ta, "Uploads closed") => Some("பதிவேற்றம் மூடப்பட்டது"),
        (Locale::Ar, "Uploads closed") => Some("الرفع مغلق"),

        (Locale::Hi, "Uploads open") => Some("अपलोड खुले"),
        (Locale::Ta, "Uploads open") => Some("பதிவேற்றம் திறந்துள்ளது"),
        (Locale::Ar, "Uploads open") => Some("الرفع مفتوح"),

        (Locale::Hi, "Used") => Some("उपयोग किया गया"),
        (Locale::Ta, "Used") => Some("பயன்படுத்தப்பட்டது"),
        (Locale::Ar, "Used") => Some("مستخدم"),

        (Locale::Hi, "locked") => Some("लॉक किया गया"),
        (Locale::Ta, "locked") => Some("பூட்டப்பட்டது"),
        (Locale::Ar, "locked") => Some("مقفل"),

        (Locale::Hi, "papers") => Some("पेपर"),
        (Locale::Ta, "papers") => Some("��ாள்கள்"),
        (Locale::Ar, "papers") => Some("أوراق"),

        (Locale::Hi, "used") => Some("उपयोग किया गया"),
        (Locale::Ta, "used") => Some("பயன்படுத்தப்பட்டது"),
        (Locale::Ar, "used") => Some("مستخدم"),

        (Locale::Hi, "ERP Office") => Some("ERP ऑफिस"),
        (Locale::Ta, "ERP Office") => Some("ERP ஆபீஸ்"),
        (Locale::Ar, "ERP Office") => Some("ERP أوفيس"),

        (Locale::Hi, "Edit in ERP Office") => Some("ERP ऑफिस में संपादित करें"),
        (Locale::Ta, "Edit in ERP Office") => Some("ERP ஆபீஸில் திருத்து"),
        (Locale::Ar, "Edit in ERP Office") => Some("تحرير في ERP أوفيس"),

        (Locale::Hi, "Close editor") => Some("संपादक बंद करें"),
        (Locale::Ta, "Close editor") => Some("திருத்தியை மூடு"),
        (Locale::Ar, "Close editor") => Some("إغلاق المحرر"),

        (Locale::Hi, "Lite mode") => Some("लाइट मोड"),
        (Locale::Ta, "Lite mode") => Some("லைட் பயன்முறை"),
        (Locale::Ar, "Lite mode") => Some("الوضع الخفيف"),

        (Locale::Hi, "Off") => Some("बंद"),
        (Locale::Ta, "Off") => Some("அணை"),
        (Locale::Ar, "Off") => Some("إيقاف"),

        (Locale::Hi, "On · reduced motion and smaller pages") => Some("चालू · कम एनिमेशन और छोटे पेज"),
        (Locale::Ta, "On · reduced motion and smaller pages") => {
            Some("இயக்கம் குறைவு · சிறிய பக்கங்கள்")
        }
        (Locale::Ar, "On · reduced motion and smaller pages") => {
            Some("مفعّل · حركة أقل وصفحات أصغر")
        }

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

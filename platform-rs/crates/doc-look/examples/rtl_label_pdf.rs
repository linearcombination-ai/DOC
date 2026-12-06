#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::type_complexity)]
//! Writes the PDF source (the HTML Prince or WeasyPrint reads) of a small document whose label set is Standard Arabic, Persian or Urdu, through the same look code the
//! pipeline calls (`pdf_document_dir`, `part_html`, `marked_footer`). A hand check, not a test: sample verse text, the labels are the shipped drafts (`DOC_L10N_APPROVAL=draft`
//! words are read here directly: the example asks the draft store, whatever the environment says).
//!
//!     cargo run -p doc-look --example rtl_label_pdf -- OUT_DIR [LANG...]      writes OUT_DIR/<lang>.html for each of arb fa ur (or those named)
//!     prince OUT_DIR/ur.html -o OUT_DIR/ur.pdf ; pdftoppm -png -r 70 OUT_DIR/ur.pdf OUT_DIR/ur
use doc_l10n::{shipped_store, Approval, Group, Labeler};
use doc_look::css::marked_footer;
use doc_look::html::{part_html, pdf_document_dir, rtl_label_language, VERSE_NOTICE_CLASS};

/// (language code, English name, own name, book name, three sample verses, a note, two list items, a paragraph of Latin and digit runs)
const SAMPLES: [(&str, &str, &str, &str, [&str; 3], &str, [&str; 2], &str); 3] = [
    (
        "arb",
        "Arabic (Standard)",
        "العربية",
        "لوقا",
        ["في البدء كان الكلمة، والكلمة كان عند الله، وكان الكلمة الله. هذا كان في البدء عند الله.", "كل شيء به كان، وبغيره لم يكن شيء مما كان. وُلد في سنة 2026 و ٢٠٢٦ م.", "فيه كانت الحياة، والحياة كانت نور الناس."],
        "ملاحظة: كلمة «Logos» اليونانية تعني الكلمة، انظر Translation Notes.",
        ["الأول: Alkitab Yang Terbuka 2026", "الثاني: unfoldingWord® Greek New Testament"],
        "يستخدم DOC ملفات PDF و USFM و Docx، والعنوان https://bibleineverylanguage.org/ar، والأرقام 1,2,5-7,20 والصفحة 12 من 345 (انظر RG1).",
    ),
    (
        "fa",
        "Persian (Farsi)",
        "فارسی",
        "لوقا",
        ["در ابتدا کلمه بود و کلمه نزد خدا بود و کلمه خدا بود. این در ابتدا نزد خدا بود.", "همه چیز به وسیله او آفریده شد و بدون او چیزی از موجودات آفریده نشد. در سال 2026 میلادی.", "در او حیات بود و حیات نور انسانها بود."],
        "یادداشت: واژه یونانی «Logos» به معنی کلمه است، به Translation Notes نگاه کنید.",
        ["اول: Alkitab Yang Terbuka 2026", "دوم: unfoldingWord® Greek New Testament"],
        "DOC فایلهای PDF و USFM و Docx را میسازد، نشانی https://bibleineverylanguage.org/fa، شماره های 1,2,5-7,20 و صفحه 12 از 345 (RG1 را ببینید).",
    ),
    (
        "ur",
        "Urdu",
        "اردو",
        "لوقا",
        ["ابتدا میں کلام تھا اور کلام خدا کے ساتھ تھا اور کلام خدا تھا۔ یہی ابتدا میں خدا کے ساتھ تھا۔", "سب چیزیں اسی کے وسیلہ سے پیدا ہوئیں اور جو کچھ پیدا ہوا ہے اس میں کوئی چیز اس کے بغیر پیدا نہیں ہوئی۔ سن 2026 عیسوی۔", "اسی میں زندگی تھی اور وہ زندگی آدمیوں کا نور تھی۔"],
        "نوٹ: یونانی لفظ «Logos» کا مطلب کلام ہے، دیکھیں Translation Notes۔",
        ["پہلا: Alkitab Yang Terbuka 2026", "دوسرا: unfoldingWord® Greek New Testament"],
        "DOC فائلیں PDF اور USFM اور Docx بناتا ہے، پتہ https://bibleineverylanguage.org/ur، اعداد 1,2,5-7,20 اور صفحہ 12 از 345 (RG1 دیکھیں)۔",
    ),
];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The notice for a language with no verse text, the draft message as STET reads it under `DOC_L10N_APPROVAL=draft` (the DOC and Passages documents read approved text only: English today).
fn notice(labeler: &Labeler, code: &str, shown: &str) -> String {
    let entry = labeler.store().readable_kind(code, "common_stet_no_verse_text").expect("the draft notice");
    doc_l10n::Message::new(entry.0.message.source()).format(code, &[("language", shown.into())]).unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = std::path::PathBuf::from(args.first().expect("OUT_DIR"));
    std::fs::create_dir_all(&out).unwrap();
    let wanted: Vec<&str> = if args.len() > 1 { args[1..].iter().map(String::as_str).collect() } else { vec!["arb", "fa", "ur"] };
    let labeler = Labeler::with_store(shipped_store(Approval::Draft));
    for (code, english, own, book, verses, note, items, mixed) in SAMPLES {
        if !wanted.contains(&code) {
            continue;
        }
        let labels = labeler.resolve(Group::Doc, code);
        assert_eq!(labels.language, code, "the draft must be there");
        let sep = labels.text("common_list_separator");
        let resources = [labels.text("doc_resource_name_ulb"), labels.text("doc_resource_name_tn")].join(&sep);
        let title1 = labels.fmt("doc_title_page_line", &[("language", english.into()), ("own_name", own.into()), ("resources", resources.as_str().into()), ("books", book.into())]);
        let footer = marked_footer(&labels);
        let lang = rtl_label_language(code).expect("an Arabic-script label language");
        let mut body = String::new();
        let mut rtl_part = format!("<h1 class=\"resource-title\">{}</h1><p class=\"line-space\"></p>", escape(&labels.text("doc_resource_name_ulb")));
        rtl_part.push_str(&format!("<p class=\"ulb-chapter-num\">1</p><p class=\"ulb-text\"><sup class=\"vn\">1</sup>{} <sup class=\"vn\">2</sup>{} <sup class=\"vn\">3</sup>{}</p>", escape(verses[0]), escape(verses[1]), escape(verses[2])));
        // the verse-number hazard: verse 4 ends in a Latin run and a full stop, verse 5 begins with a Latin word, verse 6 ends in digits (the marks round the numbers cure the order)
        rtl_part.push_str(&format!("<p class=\"ulb-text\"><sup class=\"vn\">4</sup>{} See USFM. <sup class=\"vn\">5</sup>Alkitab {} <sup class=\"vn\">6</sup>{} 2026 <sup class=\"vn\">7</sup>{}</p>", escape(verses[0]), escape(verses[1]), escape(verses[2]), escape(verses[0])));
        rtl_part.push_str(&format!("<p class=\"ulb-text\">{}</p>", escape(mixed)));
        rtl_part.push_str(&format!("<h4 class=\"tn-note\">{}</h4><p class=\"indented\">{}</p>", escape(&labels.text("doc_resource_name_tn")), escape(note)));
        rtl_part.push_str(&format!("<ul><li class=\"bullet-3\">{}</li><li class=\"bullet-3\">{}</li></ul>", escape(items[0]), escape(items[1])));
        rtl_part.push_str(&format!("<p class=\"{VERSE_NOTICE_CLASS}\">{}</p>", escape(&notice(&labeler, code, english))));
        body.push_str(&part_html(&rtl_part, true, true, Some(code)));
        // a left-to-right part (English commentary) of the same document: wrapped in dir=ltr
        body.push_str(&part_html("<h1 class=\"resource-title\">Translation Notes (English part)</h1><p class=\"ulb-text\"><sup class=\"vn\">1</sup>In the beginning was the Word, DOC PDF USFM 2026.</p><ul><li class=\"bullet-3\">One</li><li class=\"bullet-3\">Two</li></ul>", false, true, None));
        let html = pdf_document_dir(&body, book, &title1, book, 2026, Some(&footer), Some(lang), true);
        // the same document without the marks round the verse numbers: what the order was before the fence
        std::fs::write(out.join(format!("{code}-nofence.html")), html.replace(doc_look::html::VERSE_NUMBER_MARK, "")).unwrap();
        std::fs::write(out.join(format!("{code}.html")), html).unwrap();
        // the control: the same text in a left-to-right document with English labels (no wrapper, no direction): what the page boxes and header do without any right-to-left rule
        let control = doc_look::html::pdf_document_with(&rtl_part, book, "Control (English labels): same text", book, 2026, None);
        std::fs::write(out.join(format!("{code}-control.html")), control).unwrap();
        println!("{code}: {title1} | footer {footer:?}");
    }
}

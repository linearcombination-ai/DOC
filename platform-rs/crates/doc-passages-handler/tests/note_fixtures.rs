#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]
//! The books of the note-language cases (captain 2026-12-12): what a document of two languages needs to show, in each column, a verse the other language has and this Bible does not, a
//! bridge, and a passage with no text. Synthetic books of English, Spanish (es-419) and Arabic (arb, the language of the catalog's Arabic machine drafts), our own words. Included by
//! `#[path]` into the Passages and STET handlers' tests, next to `numbers_fixtures.rs`, so both documents are made from the very same books.

/// English with a bridge (John 5:5-6 and 6:4-5) and every verse of John 3:16-18.
pub const JHN_EN: &str = r#"\id JHN
\c 3
\p
\v 16 For God so loved the world that he gave his only Son.
\v 17 God did not send his Son into the world to condemn it.
\v 18 Whoever believes is not condemned.
\c 5
\p
\v 4 Verse four of chapter five.
\v 5-6 One man there had been an invalid for thirty-eight years. When Jesus saw him he spoke to him.
\v 7 The sick man answered that he had no one to help him.
\c 6
\p
\v 3 Verse three of chapter six.
\v 4-5 The Passover was near, and a great crowd was following him.
\v 6 Verse six of chapter six.
\c 9
\p
\v 2 The word of verse two.
\v 3 The word of verse three.
\v 4 The word of verse four.
"#;

pub const PSA_EN: &str = r#"\id PSA
\c 3
\p
\v 1 Lord, how many are my foes, how many rise up against me.
\v 2 Many are saying of me, there is no help for him.
\v 3 But you, Lord, are a shield around me.
"#;

/// Spanish (es-419): no verse 3 in John 9, a bridge 5-6 in John 5 that English writes as one bridge too, no Psalms.
pub const JHN_ES: &str = r#"\id JHN
\c 3
\p
\v 16 Porque de tal manera amó Dios al mundo que dio a su Hijo unigénito.
\v 17 Dios no envió a su Hijo al mundo para condenar al mundo.
\v 18 El que cree en él no es condenado.
\c 5
\p
\v 4 El versículo cuatro del capítulo cinco.
\v 5-6 Había allí un hombre que llevaba treinta y ocho años enfermo. Jesús lo vio y le habló.
\v 7 El enfermo le respondió que no tenía a nadie.
\c 6
\p
\v 3 El versículo tres del capítulo seis.
\v 4 La Pascua estaba cerca, y una gran multitud lo seguía.
\v 5 El versículo cinco del capítulo seis.
\c 9
\p
\v 2 La palabra del versículo dos.
\v 4 La palabra del versículo cuatro.
"#;

/// Arabic (arb): no verse 17 in John 3, a bridge 5-6 in John 5, the verses 4a and 4b, a book (Jude) that English does not have, no Psalms.
pub const JHN_AR: &str = "\\id JHN
\\c 3
\\p
\\v 16 لأنه هكذا أحب الله العالم حتى بذل ابنه الوحيد.
\\v 18 الذي يؤمن به لا يدان.
\\c 5
\\p
\\v 4 الآية الرابعة من الأصحاح الخامس.
\\v 5-6 رجل كان هناك مريضا منذ ثمان وثلاثين سنة.
\\v 7 أجابه المريض أنه ليس له أحد.
\\c 6
\\p
\\v 3 الآية الثالثة.
\\v 4 الآية الرابعة كاملة.
\\v 5 الآية الخامسة.
\\v 6 الآية السادسة.
";

pub const JUD_AR: &str = "\\id JUD
\\c 1
\\p
\\v 3 الآية الثالثة من رسالة يهوذا.
\\v 4 الآية الرابعة من رسالة يهوذا.
";

/// A book's name in a language, as a reference line writes it.
pub fn name(book: &str, lang: &str) -> &'static str {
    match (lang, book) {
        ("es-419", "jhn") => "Juan",
        ("es-419", "psa") => "Salmos",
        ("arb", "jhn") => "يوحنا",
        ("arb", "jud") => "يهوذا",
        ("arb", "psa") => "المزامير",
        (_, "jhn") => "John",
        (_, "psa") => "Psalms",
        (_, "jud") => "Jude",
        _ => "?",
    }
}

/// One reference of a case: `(id, title, book, chapter, verses, headword in English, headword in Arabic, headword in Spanish)`.
pub struct Sample {
    pub id: &'static str,
    pub title: &'static str,
    pub book: &'static str,
    pub chapter: i64,
    pub spec: &'static str,
}

const fn s(id: &'static str, title: &'static str, book: &'static str, chapter: i64, spec: &'static str) -> Sample {
    Sample { id, title, book, chapter, spec }
}

/// English and Spanish: a bridge in both languages' text, a verse missing in Spanish, a passage with no text in Spanish (the Psalm) and in English (none: see the Arabic pair).
pub fn es_samples() -> Vec<Sample> {
    vec![
        s("N1", "bridge 5-6 in both texts, member 5 asked", "jhn", 5, "5"),
        s("N2", "verse 3 missing in Spanish (John 9:2-4)", "jhn", 9, "2-4"),
        s("N3", "English writes 4-5 as a bridge, Spanish does not (John 6:4)", "jhn", 6, "4"),
        s("N4", "a passage Spanish has no text for (Psalm 3:1-2)", "psa", 3, "1-2"),
    ]
}

/// Arabic and English: a verse missing in Arabic, a bridge in Arabic (5-6) and in English (4-5), a passage with no text in Arabic (the Psalm) and in English (Jude).
pub fn ar_samples() -> Vec<Sample> {
    vec![
        s("N5", "verse 17 missing in Arabic (John 3:16-18)", "jhn", 3, "16-18"),
        s("N6", "bridge 5-6 in the Arabic text, member 5 asked", "jhn", 5, "5"),
        s("N7", "bridge 4-5 in the English text, member 4 asked", "jhn", 6, "4"),
        s("N8", "a passage Arabic has no text for (Psalm 3:1-2)", "psa", 3, "1-2"),
        s("N9", "a passage English has no text for (Jude 3-4)", "jud", 1, "3-4"),
    ]
}

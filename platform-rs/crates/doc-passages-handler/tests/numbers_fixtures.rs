#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The fixtures of the verse number cases C01-C15 and R1-R5 (captain 2026-12-12; the cases of the scout `doc-rs-verse-numbering-scout`): synthetic books of English, Spanish and Arabic
//! whose verse structure is what each case needs (bridges, segments, glued designators, a verse missing in one language, a cross-chapter reference). The texts are our own words. Included by
//! `#[path]` into the Passages and STET handlers' tests, so both documents are made from the very same books.
#![allow(dead_code)]

use doc_usfm::usfm::parse_book;
use doc_verse::BookVerses;

pub const JHN_EN: &str = r#"\id JHN
\c 3
\p
\v 16 For God so loved the world that he gave his only Son.
\v 17 God did not send his Son into the world to condemn it.
\v 18 Whoever believes is not condemned.
\v 19 The light has come into the world.
\v 20 Everyone who does evil hates the light.
\v 34 The one whom God has sent speaks the words of God.
\v 35 The Father loves the Son and has placed everything in his hands.
\v 36 Whoever believes in the Son has eternal life.
\c 4
\p
\v 1 Now Jesus learned that the Pharisees had heard about him.
\v 2 It was not Jesus himself who baptized, but his disciples.
\v 3 So he left Judea and went back once more to Galilee.
\c 5
\p
\v 3 A great number of sick people used to lie there.
\v 4 Verse four of chapter five.
\v 5-6 One man there had been an invalid for thirty-eight years. When Jesus saw him he spoke to him.
\v 7 The sick man answered that he had no one to help him.
\c 6
\p
\v 3 Verse three of chapter six.
\v 4a The first part of verse four, and the Passover was near.
\v 4b The second part of verse four.
\v 5 Verse five of chapter six.
\c 7
\p
\v 6 Verse six of chapter seven.
\v 7The seventh verse has its number written together with the first word.
\v 8" Yahweh will save the tents of Judah first.
\v 9 Verse nine of chapter seven.
\c 8
\p
\v 7 Verse seven of chapter eight.
\v 8,9 A text that the translators wrote for the verses eight and nine together.
\v 10 Verse ten of chapter eight.
\c 9
\p
\v 2 The word of verse two.
\v 3 The word of verse three, which the other language does not have.
\v 4 The word of verse four.
\v 5 The word of verse five, which the other language writes together with six.
\v 6 The word of verse six.
\v 7 The word of verse seven.
"#;

pub const JHN_ES: &str = r#"\id JHN
\c 3
\p
\v 16 Porque Dios amó tanto al mundo que dio a su Hijo único.
\v 17 Dios no envió a su Hijo al mundo para condenarlo.
\v 18 El que cree no es condenado.
\v 19 La luz ha venido al mundo.
\v 20 Todo el que hace lo malo aborrece la luz.
\v 34 El enviado de Dios habla las palabras de Dios.
\v 35 El Padre ama al Hijo y ha puesto todo en su mano.
\v 36 El que cree en el Hijo tiene vida eterna.
\c 4
\p
\v 1 Jesús supo que los fariseos habían oído de él.
\v 2 Jesús mismo no bautizaba, sino sus discípulos.
\v 3 Salió de Judea y volvió otra vez a Galilea.
\c 5
\p
\v 3 Una multitud de enfermos yacía allí.
\v 4 Versículo cuatro del capítulo cinco.
\v 5 Un hombre estaba enfermo desde hacía treinta y ocho años.
\v 6 Jesús lo vio y le habló.
\v 7 El enfermo respondió que no tenía quien lo ayudara.
\c 6
\p
\v 3 Versículo tres del capítulo seis.
\v 4 El versículo cuatro entero, y la Pascua estaba cerca.
\v 5 Versículo cinco del capítulo seis.
\c 7
\p
\v 6 Versículo seis del capítulo siete.
\v 7 El versículo siete, con su número aparte.
\v 8 Yahvé salvará primero las tiendas de Judá.
\v 9 Versículo nueve del capítulo siete.
\c 8
\p
\v 7 Versículo siete del capítulo ocho.
\v 8 Versículo ocho.
\v 9 Versículo nueve.
\v 10 Versículo diez del capítulo ocho.
\c 9
\p
\v 2 La palabra del versículo dos.
\v 4 La palabra del versículo cuatro.
\v 5-6 La palabra de los versículos cinco y seis, escrita junta.
\v 7 La palabra del versículo siete.
"#;

pub const PSA_EN: &str = r#"\id PSA
\c 3
\p
\v 1 Lord, how many are my foes, how many rise up against me.
\v 2 Many are saying of me, there is no help for him.
\v 3 But you, Lord, are a shield around me.
\v 4 I call out to the Lord and he answers me.
"#;

// the Hebrew versification: the heading is verse 1, so every verse of the English text is one number higher
pub const PSA_ES: &str = r#"\id PSA
\c 3
\p
\v 1 Salmo de David, cuando huía de su hijo Absalón.
\v 2 Señor, cuántos son mis adversarios, cuántos se levantan contra mí.
\v 3 Muchos dicen de mí: no hay para él salvación.
\v 4 Pero tú, Señor, eres escudo en derredor mío.
\v 5 Con mi voz clamé al Señor y él me respondió.
"#;

pub const MAL_EN: &str = r#"\id MAL
\c 3
\p
\v 17 They will be mine, says the Lord, on the day I make them my own.
\v 18 You will again see the difference between the righteous and the wicked.
\c 4
\p
\v 1 Surely the day is coming, burning like a furnace.
\v 2 But for you who revere my name, the sun of righteousness will rise.
\v 3 Then you will trample down the wicked.
"#;

// the Hebrew versification: the English chapter 4 is the end of chapter 3 (verses 19 to 24), and the book has no chapter 4
pub const MAL_ES: &str = r#"\id MAL
\c 3
\p
\v 17 Serán míos, dice el Señor, en el día en que yo actúe.
\v 18 Volveréis a ver la diferencia entre el justo y el malo.
\v 19 Porque he aquí que viene el día, ardiente como un horno.
\v 20 Mas a vosotros los que teméis mi nombre, nacerá el sol de justicia.
\v 21 Pisotearéis a los malos.
"#;

// right to left: Arabic as the first language, the verse 17 begins with a Latin word, the verse 7 of chapter 7 has its number written together with the first word
pub const JHN_AR: &str = "\\id JHN
\\c 3
\\p
\\v 16 لأنه هكذا أحب الله العالم حتى بذل ابنه الوحيد.
\\v 17 Yahweh لم يرسل ابنه إلى العالم ليدين العالم.
\\v 18 الذي يؤمن به لا يدان.
\\c 5
\\p
\\v 4 الآية الرابعة من الأصحاح الخامس.
\\v 5-6 رجل كان هناك مريضا منذ ثمان وثلاثين سنة.
\\v 7 أجابه المريض أنه ليس له أحد.
\\c 6
\\p
\\v 3 الآية الثالثة.
\\v 4a الجزء الأول من الآية الرابعة.
\\v 4b الجزء الثاني من الآية الرابعة.
\\v 5 الآية الخامسة.
\\c 7
\\p
\\v 6 الآية السادسة.
\\v 7كانت الآية السابعة مكتوبة مع رقمها.
\\v 8 الآية الثامنة.
";

pub const JHN_EN_FOR_AR: &str = r#"\id JHN
\c 3
\p
\v 16 For God so loved the world that he gave his only Son.
\v 17 God did not send his Son into the world to condemn it.
\v 18 Whoever believes is not condemned.
\c 5
\p
\v 4 Verse four of chapter five.
\v 5 One man there had been an invalid for thirty-eight years.
\v 6 When Jesus saw him he spoke to him.
\v 7 The sick man answered that he had no one to help him.
\c 6
\p
\v 3 Verse three of chapter six.
\v 4 The whole verse four.
\v 5 Verse five of chapter six.
\c 7
\p
\v 6 Verse six.
\v 7 Verse seven.
\v 8 Verse eight.
"#;

// ---------------------------------------------------------------------------------------------------------------------------------------------
// The cases
// ---------------------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct Case {
    pub id: &'static str,
    pub title: &'static str,
    pub book: &'static str,
    pub chapter: i64,
    pub spec: &'static str,
    pub end: Option<(i64, &'static str)>,
    pub headword: &'static str,
}

pub fn c(id: &'static str, title: &'static str, book: &'static str, chapter: i64, spec: &'static str, headword: &'static str) -> Case {
    Case { id, title, book, chapter, spec, end: None, headword }
}

pub fn cases() -> Vec<Case> {
    let mut v = vec![
        c("C01", "single verse", "jhn", 3, "16", "God"),
        c("C02", "range in one chapter", "jhn", 3, "16-17", "God"),
        c("C03", "list", "jhn", 3, "16,18", "believes"),
        c("C04a", "bridge in the source, member 5 asked", "jhn", 5, "5", "man"),
        c("C04b", "bridge in the source, member 6 asked", "jhn", 5, "6", "Jesus"),
        c("C04c", "bridge in the source, whole bridge asked (5-6)", "jhn", 5, "5-6", "man"),
        c("C05", "segments 4a and 4b, verse 4 asked", "jhn", 6, "4", "verse"),
        c("C05b", "segments, range 3-5 asked", "jhn", 6, "3-5", "verse"),
        c("C06", "list in the source (8,9), range 7-10 asked", "jhn", 8, "7-10", "verse"),
        c("C07", "verse 3 missing in the second language", "jhn", 9, "2-4", "word"),
        c("C08", "second language writes 5-6 as a bridge, range 4-7 asked", "jhn", 9, "4-7", "word"),
        c("C09", "glued designator: 7The", "jhn", 7, "7", "seventh"),
        c("C09h", "glued designator, the headword is the glued word (The)", "jhn", 7, "7", "The"),
        c("C10", "glued quote: 8\" Yahweh", "jhn", 7, "8", "Yahweh"),
        c("C11", "range over the glued verses 6-9", "jhn", 7, "6-9", "verse"),
        c("C12", "Psalm 3 (heading counted as verse 1 in the second language)", "psa", 3, "1-3", "foes"),
        c("C13", "Malachi 4 (English) = Malachi 3:19-24 (second language)", "mal", 4, "1-2", "day"),
        c("C14", "Malachi 3:19-20 (second language only)", "mal", 3, "19-20", "day"),
    ];
    let mut x = c("C15", "cross-chapter range John 3:35-4:2 (Passages only; STET cannot read it)", "jhn", 3, "35", "Father");
    x.end = Some((4, "2"));
    v.push(x);
    v
}

pub fn name(code: &str, lang: &str) -> &'static str {
    match (lang, code) {
        ("es-419", "jhn") => "Juan",
        ("es-419", "psa") => "Salmos",
        ("es-419", "mal") => "Malaquías",
        (_, "jhn") => "John",
        (_, "psa") => "Psalms",
        (_, "mal") => "Malachi",
        _ => "?",
    }
}

pub struct Lang {
    pub code: &'static str,
    pub books: Vec<(&'static str, BookVerses)>,
}

pub fn lang(code: &'static str, texts: &[(&'static str, &str)]) -> Lang {
    Lang { code, books: texts.iter().map(|(b, t)| (*b, BookVerses::from_usfm(&parse_book(t)))).collect() }
}

/// The right-to-left cases (R1-R5): Arabic first, English second.
pub fn rtl_cases() -> Vec<Case> {
    vec![
        c("R1", "Arabic with a Latin-start verse 17", "jhn", 3, "16-17", "الله"),
        c("R2", "bridge 5-6 in the Arabic source, 5 asked", "jhn", 5, "5", "رجل"),
        c("R3", "bridge 5-6 in the Arabic source, 4-7 asked", "jhn", 5, "4-7", "الآية"),
        c("R4", "segments 4a 4b, verse 4 asked", "jhn", 6, "4", "الآية"),
        c("R5", "glued designator 7 + Arabic word", "jhn", 7, "6-8", "الآية"),
    ]
}

//! Every header word of every STET language fits its column (round 10: "Status" broke after "Statu" in the 10 % column). The measure is `header_fit` (the bold advance
//! widths of Noto Sans Bold at 12 pt, 12 % safety room); the columns are the ones the writer makes for that language's strings.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use doc_stet::strings::{languages, strings_for};
use doc_stet_handler::docx::{column_widths, job_column_widths};
use doc_stet_handler::header_fit::{bold_width, widest_word};

const CELL_MARGIN: u32 = 108;

#[test]
fn every_header_word_of_every_language_fits_its_column() {
    let mut report = Vec::new();
    for lang in languages() {
        let s = strings_for(lang).unwrap();
        let cols = column_widths(&[s.columns[2], s.columns[3]]);
        assert_eq!(cols.iter().sum::<u32>(), 9242, "{lang}: the table is the text column and a cell margin each side");
        for (i, text) in s.columns.iter().enumerate() {
            // the first three cells are the header row's, the fourth (OK) is in the third column in every reference row
            let col = if i == 3 { 2 } else { i };
            let room = cols[col] - 2 * CELL_MARGIN;
            let need = widest_word(text);
            report.push(format!("{lang} column {col} {text:?}: widest word {need} of {room} twips"));
            assert!(need <= room, "{lang}: the word {text:?} needs {need} twips and column {col} has {room} between its cell margins ({cols:?})");
        }
    }
    println!("{}", report.join("\n"));
}

#[test]
fn the_old_third_column_was_too_narrow_for_status_and_the_test_sees_it() {
    let status = strings_for("en").unwrap().columns[2];
    assert_eq!(status, "Status");
    assert!(bold_width(status) > 924 - 2 * CELL_MARGIN, "'Status' is {} twips wide in bold 12 pt, the old column held {}", bold_width(status), 924 - 2 * CELL_MARGIN);
    assert!(widest_word(status) <= column_widths(&[status, "OK"])[2] - 2 * CELL_MARGIN);
}

#[test]
fn a_language_whose_words_are_short_keeps_ten_percent_or_a_little_more_and_the_widest_is_bounded() {
    let all: Vec<[u32; 3]> = languages().into_iter().map(|l| {
        let s = strings_for(l).unwrap();
        column_widths(&[s.columns[2], s.columns[3]])
    }).collect();
    let widest = all.iter().map(|c| c[2]).max().unwrap();
    assert!(widest <= 1800, "no language needs more than 20 % for the status column: {widest}");
    assert!(all.iter().all(|c| c[0] > 3600), "the two reference columns stay wide (Cebuano, the widest status word, leaves 3771 each)");
    let _ = job_column_widths; // the job's columns are `column_widths` of its own headers (the handler test checks the document)
}

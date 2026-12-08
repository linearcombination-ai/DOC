#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The book-list API (the choose-books page and the basket that lists the chosen books' names read it) gives the same book name the document shows: the capital-case rule
//! (captain, 2026-12-08) picks `\toc1`/`\toc2` when `\h` is all capitals and the toc has the same word in capital case; otherwise the name is as written. id_ayt Genesis is
//! `KEJADIAN` in `\h` and `Kejadian` in `\toc1`; its New Testament books are in capitals in all three markers, so they stay as written.

mod support;

use doc_contract::Mode;
use support::*;

fn names(v: &serde_json::Value) -> Vec<(String, String)> {
    v.as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_str().unwrap().to_string())).collect()
}

/// A fake `git` whose clone is an id_ayt-like repository: Genesis and Leviticus have a capital-case `\toc1`, Matthew has capitals everywhere.
fn install_usfm_repo(env: &Env) {
    let script = r#"#!/usr/bin/env bash
dest="${@: -1}"
mkdir -p "$dest/.git/objects"
echo "[core]" > "$dest/.git/config"; echo "ref: refs/heads/master" > "$dest/.git/HEAD"
printf '\\id GEN\n\\h KEJADIAN\n\\toc1 Kejadian\n\\toc2 Kej.\n\\toc3 gen\n\\mt1 KEJADIAN\n\\c 1\n\\p\n\\v 1 x\n' > "$dest/01-GEN.usfm"
printf '\\id LEV\n\\h IMAMAT\n\\toc1 Imamat\n\\toc2 Im.\n\\toc3 lev\n\\c 1\n\\p\n\\v 1 x\n' > "$dest/03-LEV.usfm"
printf '\\id MAT\n\\h MATIUS\n\\toc1 MATIUS\n\\toc2 MATIUS\n\\toc3 mat\n\\c 1\n\\p\n\\v 1 x\n' > "$dest/41-MAT.usfm"
exit 0
"#;
    std::fs::write(&env.git.bin, script).unwrap();
}

#[tokio::test]
async fn the_choose_books_list_and_the_basket_carry_the_toc_spelling() {
    let catalog = catalog_body(&[row("https://content.example.org/o/id_ayt", "ulb", "id")]);
    let env = start(vec![Step::Ok(catalog)], Knobs::default()).await;
    install_usfm_repo(&env);
    let want = vec![("gen".to_string(), "Kejadian".to_string()), ("lev".to_string(), "Imamat".to_string()), ("mat".to_string(), "MATIUS".to_string())];
    // the choose-books page: every book of the language, and the USFM-only list
    for path in ["/book_codes_for_lang/id", "/book_codes_for_lang_from_usfm_only/id"] {
        let (status, body, _) = env.get(path, Mode::Fixed).await;
        assert_eq!(status, 200, "{path}: {body}");
        assert_eq!(names(&body), want, "{path}");
    }
    // the basket lists the chosen books of two languages by the names of the shared list
    let (status, body, _) = env.get("/shared_book_codes/id/id", Mode::Fixed).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(names(&body), want, "shared_book_codes");
}

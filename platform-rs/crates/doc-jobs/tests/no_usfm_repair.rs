#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! DOC does NOT repair USFM, in any app (captain, 2026-12-08). The Python repair rules are a test-only oracle behind the Cargo feature `python-parity-oracle`: no product
//! crate may reach them, enable the feature, or read a setting that turns repair on. These checks read the sources and the manifests, so a later change that brings repair
//! back into a product path fails here and not in a document.

use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The product code of the three apps and the parse of a book: none of it names a repair function, the list of the old repairs or a setting for them.
#[test]
fn the_product_paths_of_the_three_apps_do_not_call_the_repair_rules() {
    for file in ["doc-jobs/src/pipeline.rs", "doc-passages-handler/src/lib.rs", "doc-stet-handler/src/lib.rs", "doc-usfm/src/usfm.rs", "doc-usfm/src/source_findings.rs", "doc-usfm/src/source_detect.rs", "doc-canon/src/lib.rs"] {
        let text = read(file);
        // the re-export in doc-canon is the one allowed mention, and it is behind the feature
        let product: String = if file == "doc-canon/src/lib.rs" { text.replace("#[cfg(feature = \"python-parity-oracle\")]\npub use doc_usfm::usfm_fixes;\n", "") } else { text };
        for banned in ["usfm_fixes", "fix_book", "needs_fixing", "fix_usfm", "RESOURCES_WITH_USFM_DEFECTS", "DOC_CHECK_USFM", "CHECK_ALL_BOOKS_FOR_LANGUAGE", "usfm_repair", "parse_book_repaired", "repair_bare_verses"] {
            // a comment may say that repair is gone; code may not use it
            let code: String = product.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
            assert!(!code.contains(banned), "{file} uses `{banned}`: DOC does not repair USFM");
        }
    }
}

/// Only the test support of the parity comparisons may turn the oracle feature on, and only as a dev-dependency.
#[test]
fn no_product_manifest_enables_the_repair_oracle() {
    let crates = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string());
    for name in crates {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(&name).join("Cargo.toml");
        let Ok(manifest) = std::fs::read_to_string(&path) else { continue };
        // the part of the manifest before `[dev-dependencies]` (and the feature table that defines the feature) is the product's
        let product = manifest.split("[dev-dependencies]").next().unwrap_or_default();
        let product = product.split("[features]").next().unwrap_or_default();
        assert!(!product.contains("python-parity-oracle"), "{name}: the product dependencies enable `python-parity-oracle`");
        let features = manifest.split("[features]").nth(1).unwrap_or_default().split("\n[").next().unwrap_or_default();
        if name != "doc-usfm" && name != "doc-canon" {
            assert!(!features.contains("python-parity-oracle"), "{name}: a feature of its own turns the oracle on");
        }
        for line in features.lines() {
            // the only features that mention it only forward it, and none of them is a default
            if line.trim_start().starts_with("default") {
                assert!(!line.contains("python-parity-oracle"), "{name}: the oracle is a default feature");
            }
        }
    }
}

/// Without the feature there is no repair code at all: the module is not compiled (this test crate does not enable the feature on `doc-usfm`).
#[test]
fn the_repair_module_is_behind_the_feature() {
    let lib = read("doc-usfm/src/lib.rs");
    assert!(lib.contains("#[cfg(feature = \"python-parity-oracle\")]\npub mod usfm_fixes;"), "{lib}");
    assert!(lib.contains("#[cfg(feature = \"python-parity-oracle\")]\nmod usfm_fixes_tables;"));
    assert!(read("doc-usfm/Cargo.toml").contains("python-parity-oracle = []"));
}

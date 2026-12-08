#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Python-parity (`as_built`) behaviour is for the comparison with DOC's Python in CI and for tests, never for a product (captain, 2026-12-08). It lives behind the Cargo
//! feature `python-parity`: no `Mode::AsBuilt`, no emulation of DOC's process-wide state (`polluted`, the failure memory), no `X-Doc-Mode` header, no `DOC_SHELL_MODE=as_built`,
//! `DOC_PASSAGES_MODE=as_built`, `DOC_STET_MODE=as_built` or `DOC_BOOK_NAME_RULE=doc` exists in a build without it. These checks read the manifests, the Dockerfile, the compose
//! files, the workflow and the checked-in contract, so a later change that lets a product build enable the feature, or documents the header again, fails here and not in
//! production. (The pattern of `no_usfm_repair.rs`, which does the same for the repair oracle.) What the compiler proves is in CI: `cargo check --workspace --lib --bins`
//! (the product configuration: no dev-dependency, so no feature) must compile, and the smoke job sends `X-Doc-Mode: as_built` to the product stack and expects `fixed`.

use std::path::{Path, PathBuf};

fn platform() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}
fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn read_rel(rel: &str) -> String {
    read(&platform().join(rel))
}

/// The sections of a TOML manifest: `(header, body)`.
fn sections(manifest: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
    for line in manifest.lines() {
        if line.trim_start().starts_with('[') {
            out.push((line.trim().to_string(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push_str(line);
            last.1.push('\n');
        }
    }
    out
}

/// No product manifest enables the feature: not in `[dependencies]` (of any kind), not in a `default` feature, not in the workspace's dependency table. A crate may forward the
/// feature to the crates it depends on (`python-parity = ["doc-contract/python-parity"]`), and only a crate's own tests may turn it on (a self dev-dependency).
#[test]
fn no_product_manifest_enables_the_python_parity_feature() {
    let mut manifests: Vec<PathBuf> = std::fs::read_dir(platform().join("crates")).unwrap().flatten().map(|e| e.path().join("Cargo.toml")).filter(|p| p.exists()).collect();
    manifests.push(platform().join("Cargo.toml"));
    assert!(manifests.len() > 20, "{manifests:?}");
    let mut forwarding = 0;
    for path in manifests {
        let name = path.parent().unwrap().file_name().unwrap().to_string_lossy().to_string();
        for (header, body) in sections(&read(&path)) {
            let product_deps = header.contains("dependencies") && !header.contains("dev-dependencies");
            if product_deps {
                assert!(!body.contains("python-parity"), "{name}: {header} enables `python-parity` in a product dependency:\n{body}");
            }
            if header == "[features]" {
                for line in body.lines().filter(|l| l.contains("python-parity")) {
                    let t = line.trim_start();
                    assert!(!t.starts_with("default"), "{name}: the feature is a default feature: {line}");
                    // the one feature of a crate that mentions it is its own, `python-parity = [...]`, and only forwards to other crates' feature of the same name
                    assert!(t.starts_with("python-parity") || t.starts_with("python-parity-oracle") || t.starts_with('#'), "{name}: another feature turns it on: {line}");
                    if t.starts_with("python-parity =") {
                        forwarding += 1;
                    }
                }
            }
            if header.contains("dev-dependencies") {
                // a dev-dependency may enable it only on the crate itself (its own tests compare with Python) or on a crate it forwards to
                for line in body.lines().filter(|l| l.contains("\"python-parity\"")) {
                    assert!(line.trim_start().starts_with(&format!("{name} = {{ path = \".\"")) || line.contains("path = \"../") || line.contains("workspace = true"), "{name}: {line}");
                }
            }
        }
    }
    assert!(forwarding >= 10, "the crates that have as_built code forward the feature: {forwarding}");
}

/// The feature only exists where the variant does: `Mode::AsBuilt` and the parse of `as_built` are behind it in the contract.
#[test]
fn mode_as_built_is_behind_the_feature() {
    let finding = read_rel("crates/doc-contract/src/finding.rs");
    assert!(finding.contains("#[cfg(feature = \"python-parity\")]\n    AsBuilt,"), "{finding}");
    assert!(finding.contains("#[cfg(feature = \"python-parity\")]\n            \"as_built\" | \"as-built\" | \"asbuilt\" => Some(Mode::AsBuilt),"));
    assert!(finding.contains("#[default]\n    Fixed,"), "the default mode is fixed");
    assert!(read_rel("crates/doc-contract/Cargo.toml").contains("python-parity = []"));
    // the emulations of DOC's process-wide state are behind it, too
    let app = read_rel("crates/doc-app/src/lib.rs");
    for gated in ["    #[cfg(feature = \"python-parity\")]\n    failed_until:", "    #[cfg(feature = \"python-parity\")]\n    polluted:", "    #[cfg(feature = \"python-parity\")]\n    pub as_built_failure_memory:"] {
        assert!(app.contains(gated), "doc-app: {gated}");
    }
    assert!(read_rel("crates/doc-lookup/src/catalog.rs").contains("#[cfg(feature = \"python-parity\")]\n#[derive(Clone, Debug, PartialEq, Eq)]\npub enum AsBuilt {"));
}

/// The request header is not read, and the settings that ask for `as_built` are refused, in a product build.
#[test]
fn the_header_and_the_settings_that_choose_as_built_are_behind_the_feature() {
    let routes = read_rel("crates/doc-shell/src/routes.rs");
    assert!(routes.contains("#[cfg(feature = \"python-parity\")]\nconst MODE_HEADER: &str = \"x-doc-mode\";"), "the header name exists only in a parity build");
    assert!(routes.contains("#[cfg(not(feature = \"python-parity\"))]") && routes.contains("Ok(shared.default_mode)"), "a product build answers in the deployment's mode");
    assert!(!routes.contains("X-Doc-Mode"), "the header is documented nowhere in the OpenAPI annotations");
    let config = read_rel("crates/doc-shell/src/config.rs");
    assert!(config.contains("#[cfg(feature = \"python-parity\")]\n            Some(r) if r == \"doc\" =>"), "DOC_BOOK_NAME_RULE=doc");
    for (file, token) in [("crates/doc-passages/src/compat.rs", "DOC_PASSAGES_MODE"), ("crates/doc-stet/src/compat.rs", "DOC_STET_MODE")] {
        let text = read_rel(file);
        assert!(text.contains("#[cfg(feature = \"python-parity\")]\n            Some(m) if m.eq_ignore_ascii_case(\"as_built\") => Compat::as_built(),"), "{file}: {token}=as_built is behind the feature");
        assert!(text.contains("#[cfg(feature = \"python-parity\")]\n    pub const fn as_built()"), "{file}");
        assert!(text.contains("OffNeedsPythonParity"), "{file}: a `-flag` is refused in a product build");
    }
}

/// DOC's book-name normalisation (`1 Mamat` for `IMAMAT`) exists only in a parity build: the function, the `NameRule::Doc` value, and the STET handler's use of it are behind the feature,
/// and the document path asks for the name as written (captain, 2026-12-08, K5).
#[test]
fn the_book_name_normaliser_is_behind_the_feature() {
    let pytext = read_rel("crates/doc-lookup/src/pytext.rs");
    assert!(pytext.contains("#[cfg(feature = \"python-parity\")]\npub fn normalize_localized_book_name("), "the normaliser");
    assert!(pytext.contains("#[cfg(feature = \"python-parity\")]\npub fn maybe_localized_book_name("), "its Python entry point");
    let booklist = read_rel("crates/doc-lookup/src/booklist.rs");
    assert!(booklist.contains("    #[cfg(feature = \"python-parity\")]\n    Doc,"), "NameRule::Doc");
    assert!(booklist.contains("&repo.resource_type, python_names, !python_names);"), "the document path asks for the name as written, DOC's Python names only in a parity build");
    assert!(!booklist.contains("&repo.resource_type, true, true);"), "no normalised name in the document path");
    let stet = read_rel("crates/doc-stet-handler/src/lib.rs");
    assert!(stet.contains("#[cfg(feature = \"python-parity\")]\n        let rule = booklist::NameRule::Doc;"), "the STET handler reads DOC's rule only in a parity build");
}

/// The checked-in OpenAPI document and TypeScript types (the product's contract) do not mention the header or `as_built`, and no text calls it a default.
#[test]
fn the_contract_has_no_x_doc_mode_and_no_as_built() {
    for file in ["contract/openapi.json", "contract/api.d.ts", "contract/frontend-dropin.ts", "contract/passages-openapi.json", "contract/stet-openapi.json"] {
        let text = read_rel(file);
        assert!(!text.to_lowercase().contains("x-doc-mode"), "{file} documents the X-Doc-Mode header");
        assert!(!text.contains("as_built"), "{file} mentions as_built");
    }
}

/// No product image or stack builds with the feature: the Dockerfile's feature list is empty unless a build argument sets it, no product compose file sets it, and only the
/// named parity jobs of the workflow build or start the parity image.
#[test]
fn the_product_images_and_stacks_do_not_build_with_the_feature() {
    let docker = read_rel("containers/core.Dockerfile");
    assert!(docker.contains("ARG CARGO_FEATURES=\"\""), "the default feature list of the image is empty");
    assert_eq!(docker.matches("python-parity").count(), 0, "the Dockerfile names no feature: the build argument carries it");
    for compose in ["docker-compose.yml", "docker-compose.e2e.yml", "docker-compose.ui-tests.yml"] {
        let text = read_rel(compose);
        assert!(!text.contains("python-parity") && !text.contains("CARGO_FEATURES") && !text.contains(":parity"), "{compose} is a product stack and must not use the parity image");
    }
    let parity = read_rel("docker-compose.python-parity.yml");
    assert!(parity.contains("doc-rs/core:parity") && parity.contains("doc-rs/worker:parity"), "the override that points at the parity images");
    // the jobs of the workflow: which of them touch the parity image
    let workflow = std::fs::read_to_string(platform().join("../.github/workflows/platform-rs.yml")).unwrap();
    let mut job = String::new();
    let mut using: Vec<String> = Vec::new();
    let mut in_jobs = false;
    for line in workflow.lines() {
        if line == "jobs:" {
            in_jobs = true;
            continue;
        }
        if in_jobs && line.len() > 2 && line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':') && !line.trim_start().starts_with('#') {
            job = line.trim().trim_end_matches(':').to_string();
        }
        if in_jobs && !line.trim_start().starts_with('#') && (line.contains("python-parity") || line.contains("docker-compose.python-parity.yml") || line.contains("parityimage-") || line.contains("core:parity")) && !using.contains(&job) {
            using.push(job.clone());
        }
    }
    using.sort();
    let expected = ["build-parity", "e2e-ui-passages", "passages-lc", "static", "stet-lc"];
    assert_eq!(using, expected, "only these jobs may build or run the parity image (the comparison with Python's output); decide, then add the job here");
    for product_job in ["smoke", "e2e-api-rs", "e2e-native", "e2e-ui-rs", "docx", "pdf-look", "all66", "ops", "ui-layout", "bench-apps"] {
        assert!(!using.contains(&product_job.to_string()), "{product_job} represents production and must not use the parity image");
    }
}

/// K6 (captain, 2026-12-08): the job passes the corrected compat sets to the interleaver and the reader, never DOC's defective ones. The as-built sets (`BugCompat::as_built()`,
/// `ReaderCompat::as_built()`, the compat name `as_built`) are the oracle's: only tests and the oracle binaries name them.
#[test]
fn the_job_passes_the_fixed_compat_sets_and_names_no_as_built_one() {
    let pipeline = read_rel("crates/doc-jobs/src/pipeline.rs");
    assert!(pipeline.contains("\"bug_compat\": \"fixed\""), "the interleaver is asked for the fixed BugCompat");
    assert!(pipeline.contains("compat: ReaderCompat::fixed(),"), "the reader is given the fixed ReaderCompat");
    for banned in ["BugCompat::as_built", "ReaderCompat::as_built", "\"bug_compat\": \"as_built\"", "BugCompat::default", "ReaderCompat::default"] {
        assert!(!pipeline.contains(banned), "pipeline.rs names {banned}");
    }
    // no other source of the job crates builds the as-built sets
    for dir in ["crates/doc-jobs/src", "crates/doc-jobd/src", "crates/doc-shell/src", "crates/doc-app/src", "crates/doc-passages-handler/src", "crates/doc-stet-handler/src"] {
        for entry in std::fs::read_dir(platform().join(dir)).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "rs") {
                let text = read(&path);
                for banned in ["BugCompat::as_built", "ReaderCompat::as_built", "\"bug_compat\": \"as_built\""] {
                    assert!(!text.contains(banned), "{} names {banned}", path.display());
                }
            }
        }
    }
}

//! Where a refusal saying only "cannot be reached here" ([`mr_core::Why::Unreachable`]) can
//! arise. Such a refusal leaves a check unchecked instead of failed, so a place returning it for
//! a fault of the code would hide that fault: every place of the product's source that makes one
//! (or makes an `Invalid` by hand, of any kind) is listed here, with why it may.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The places allowed, as (file, the line's text): a device that cannot be opened (any back
/// end: `compile::not_opened`, called where a device is opened; its kind, `Why::unopened`, is
/// a fault under `MR_REQUIRE_GPU=1`), a capability the device lacks (`wgsl`: hardware ray queries),
/// the constructor itself and the list of every kind.
const ALLOWED: &[(&str, &str)] = &[
    ("crates/mr-core/src/compile/failure.rs", "Invalid { why, at: at.to_string(), reason: reason.to_string() }"),
    ("crates/mr-core/src/compile/failure.rs", "Why::PartsNotGiven, Why::Unreachable, Why::NotBuilt, Why::Build, Why::Failed,"),
    ("crates/mr-core/src/compile/failure.rs", "if std::env::var(REQUIRE_GPU).is_ok_and(|v| v == \"1\") { Why::Failed } else { Why::Unreachable }"),
    ("crates/mr-core/src/compile/compiled.rs", "errors.push(super::not_opened(engines[e].device, engines[e].api, why, &names));"),
    ("crates/mr-parts/apis/wgsl/mod.rs", "return Err(Invalid::new(Why::Unreachable, plan.name(n, f), \"this device offers no hardware ray queries\"));"),
];

/// What makes an unreachable refusal, or an `Invalid` by hand; a line that only compares a kind makes
/// none.
const MAKERS: &[&str] = &["Why::Unreachable", "not_opened(", "Invalid {"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        let name = e.file_name();
        if p.is_dir() {
            if !["tests", "target", "mr-testing"].contains(&name.to_str().unwrap_or_default()) {
                sources(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Every place of the product's source (not its tests) making an unreachable refusal, or an
/// `Invalid` by hand, is one listed in [`ALLOWED`]: a new one fails until listed with its reason.
#[test]
fn an_unreachable_refusal_arises_only_where_listed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    sources(&root.join("crates"), &mut files);
    let mut found = BTreeSet::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let rel = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let mut in_tests = false;
        for line in text.lines().map(str::trim) {
            in_tests |= line.starts_with("mod tests");
            let asks = line.replace("== Why::Unreachable", "").replace("!= Why::Unreachable", "");
            let made = MAKERS.iter().any(|m| asks.contains(m));
            let declared = line.starts_with("//") || line.contains("fn ") || line.starts_with("impl ") || line.starts_with("pub struct ");
            if made && !declared && !in_tests {
                found.insert((rel.clone(), line.to_string()));
            }
        }
    }
    let allowed: BTreeSet<_> = ALLOWED.iter().map(|(f, l)| (f.to_string(), l.to_string())).collect();
    let new: Vec<_> = found.difference(&allowed).collect();
    let gone: Vec<_> = allowed.difference(&found).collect();
    assert!(new.is_empty(), "places making an unreachable refusal (or an Invalid by hand) not listed with why they may: {new:#?}");
    assert!(gone.is_empty(), "listed places no longer found (list them anew): {gone:#?}");
}

use quote::ToTokens;
use std::{fs, path::Path};

// Include selected existing parent-module items without reproducing their
// implementation in this harness or bringing in the desktop process runtime.
// Missing/renamed items fail the harness build instead of silently using a shim.
pub fn source_items(root: &Path, relative: &str, names: &[&str]) -> String {
    let path = root.join(relative);
    println!("cargo:rerun-if-changed={}", path.display());
    let source = fs::read_to_string(&path).expect("read production source");
    let parsed = syn::parse_file(&source).expect("parse production source");
    let mut output = String::new();
    for name in names {
        let matches = parsed.items.iter().filter(|item| {
            let ident = match item {
                syn::Item::Fn(item) => Some(&item.sig.ident),
                syn::Item::Const(item) => Some(&item.ident),
                syn::Item::Enum(item) => Some(&item.ident),
                syn::Item::Struct(item) => Some(&item.ident),
                _ => None,
            };
            ident.is_some_and(|ident| ident.to_string() == *name)
        }).collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "expected one {name} in {relative}");
        output.push_str(&matches[0].to_token_stream().to_string());
        output.push('\n');
    }
    output
}

//! The Jeffreys-Bullen tables the crate embeds are the reference package's,
//! byte for byte. The crate keeps a copy because a published package carries
//! only files under its own folder.

use std::fs;
use std::path::Path;

#[test]
fn the_embedded_tables_are_the_reference_ones() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in ["jb.ptime", "jb.stime", "jb.table"] {
        let ours = fs::read(root.join("data/jb").join(name)).unwrap();
        let reference = fs::read(root.join("../../reference/examples/input").join(name)).unwrap();
        assert!(
            ours == reference,
            "data/jb/{name} differs from the reference"
        );
    }
}

//! Files made by the first implementation of the format (the `age` crate, 0.13). In both ways it was also tried by hand, with five sizes.

use std::io::{BufReader, Read as _};
use std::path::Path;

use cuebrook_seal::{Opening, Private, Reader};

fn read(name: &str, opening: &Opening) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    let mut out = Vec::new();
    Reader::new(BufReader::new(std::fs::File::open(path).unwrap()), opening).unwrap().read_to_end(&mut out).unwrap();
    out
}

#[test]
fn a_file_of_age_opens_with_its_key() {
    // A key that was only made for this file.
    let key = Private::from_text(include_str!("fixtures/key.txt")).unwrap();
    assert_eq!(read("key.age", &Opening::Key(&key)), [0, 1, 2, 3, 4]);
}

#[test]
#[ignore = "it needs one gigabyte of memory, that is what the file asks for"]
fn a_file_of_age_opens_with_its_password() {
    assert_eq!(read("password.age", &Opening::Password("senha ç")), [0, 1, 2, 3, 4]);
}

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write as _};
use std::path::Path;

use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{Manifest, PluginError, Result};

const MANIFEST: &str = "plugin.json";
const CODE: &str = "plugin.wasm";
const SEAL: &str = "signature.json";
/// Of the code and of the manifest. A ZIP can say that a small file becomes a very large one.
const LARGEST_CODE: u64 = 32 << 20;
const LARGEST_TEXT: u64 = 64 << 10;
const LARGEST_MODEL: u64 = 16 << 30;
const MOST_FILES: usize = 24;

/// The sum of each file, signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seal {
    /// In base64.
    pub key: String,
    pub signature: String,
}

/// A file that was read and is whole.
pub struct Package {
    pub manifest: Manifest,
    pub code: Option<Vec<u8>>,
    /// The key of who signed it. None when nobody did.
    pub author: Option<String>,
}

fn no(why: impl Into<String>) -> PluginError {
    PluginError::NotAPlugin(why.into())
}

/// The text that is signed: a line for each file, in order. The name of what it is for goes first, so it is never a signature of something else.
fn message(sums: &BTreeMap<String, String>) -> Vec<u8> {
    let mut out = b"cuebrook plugin 1\n".to_vec();
    for (name, sum) in sums {
        out.extend(format!("{sum}  {name}\n").bytes());
    }
    out
}

fn sum(mut from: impl Read) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut from, &mut hash)?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

type Zip = ZipArchive<BufReader<File>>;

fn read(zip: &mut Zip, name: &str, most: u64) -> Result<Option<Vec<u8>>> {
    let Ok(file) = zip.by_name(name) else { return Ok(None) };
    let mut out = Vec::new();
    // What the ZIP says of its size is only what it says.
    file.take(most + 1).read_to_end(&mut out)?;
    if out.len() as u64 > most { Err(no(format!("{name} is too large"))) } else { Ok(Some(out)) }
}

impl Package {
    /// Reads a file, and refuses everything in it that is not expected.
    pub fn open(path: &Path) -> Result<Self> {
        let (package, _) = Self::read(path)?;
        Ok(package)
    }

    fn read(path: &Path) -> Result<(Self, Zip)> {
        let mut zip = ZipArchive::new(BufReader::new(File::open(path)?)).map_err(|_| no("it is not a ZIP file"))?;
        if zip.len() > MOST_FILES {
            return Err(no("it has too many files"));
        }
        let manifest = read(&mut zip, MANIFEST, LARGEST_TEXT)?.ok_or_else(|| no("it has no plugin.json"))?;
        let manifest = Manifest::read(&manifest)?;
        for at in 0..zip.len() {
            let file = zip.by_index_raw(at).map_err(|_| no("it is damaged"))?;
            let name = file.name().map_err(|_| no("it has a file with a name that is not a text"))?;
            let name = name.as_ref();
            let known = [MANIFEST, CODE, SEAL].contains(&name) || manifest.models.iter().any(|model| model == name);
            if !known || !file.is_file() {
                return Err(no(format!("it has a file that is not of a plugin: {name}")));
            }
        }
        let code = read(&mut zip, CODE, LARGEST_CODE)?;
        if code.is_some() != manifest.runs() {
            return Err(no("a plugin that runs has a plugin.wasm, and only it"));
        }
        if code.as_ref().is_some_and(|code| !code.starts_with(b"\0asm\x01\0\0\0")) {
            return Err(no("plugin.wasm is not WebAssembly"));
        }
        for name in &manifest.models {
            let file = zip.by_name(name).map_err(|_| no(format!("{name} is missing")))?;
            if file.size() > LARGEST_MODEL {
                return Err(no(format!("{name} is too large")));
            }
        }
        let seal = read(&mut zip, SEAL, LARGEST_TEXT)?;
        let author = seal.map(|seal| Self::check(&mut zip, &seal)).transpose()?;
        Ok((Self { manifest, code, author }, zip))
    }

    /// The key, when the signature is of every file that is there.
    fn check(zip: &mut Zip, seal: &[u8]) -> Result<String> {
        let seal: Seal = serde_json::from_slice(seal).map_err(|_| PluginError::BadSignature)?;
        let bytes = |text: &str| STANDARD.decode(text).map_err(|_| PluginError::BadSignature);
        let mut sums = BTreeMap::new();
        let mut names = Vec::new();
        for name in zip.file_names() {
            let name = name.map_err(|_| PluginError::BadSignature)?.into_owned();
            if name != SEAL {
                names.push(name);
            }
        }
        for name in names {
            let file = zip.by_name(&name).map_err(|_| PluginError::BadSignature)?;
            sums.insert(name, sum(file)?);
        }
        UnparsedPublicKey::new(&ED25519, bytes(&seal.key)?)
            .verify(&message(&sums), &bytes(&seal.signature)?)
            .map_err(|_| PluginError::BadSignature)?;
        Ok(seal.key)
    }

    /// Writes what the plugin is in an empty folder.
    pub(crate) fn unpack(path: &Path, into: &Path) -> Result<Self> {
        let (package, mut zip) = Self::read(path)?;
        fs::create_dir_all(into)?;
        let text = serde_json::to_vec_pretty(&package.manifest).map_err(|_| no("plugin.json"))?;
        fs::write(into.join(MANIFEST), text)?;
        if let Some(code) = &package.code {
            fs::write(into.join(CODE), code)?;
        }
        for name in &package.manifest.models {
            // The name was checked: it is one file inside `models`.
            let to = into.join(name.trim_start_matches("models/"));
            let file = zip.by_name(name).map_err(|_| no("it is damaged"))?;
            let size = file.size();
            let mut out = File::create(&to)?;
            if std::io::copy(&mut file.take(LARGEST_MODEL), &mut out)? != size {
                return Err(no(format!("{name} is damaged")));
            }
            out.sync_all()?;
        }
        Ok(package)
    }
}

/// Makes a key for an author, in PKCS #8 and base64. Who has it can sign updates.
pub fn new_key() -> Result<String> {
    let random = aws_lc_rs::rand::SystemRandom::new();
    let key = Ed25519KeyPair::generate_pkcs8(&random).map_err(|_| PluginError::Failed("no key was made".into()))?;
    Ok(STANDARD.encode(key.as_ref()))
}

/// Signs these sums.
pub fn seal(sums: &BTreeMap<String, String>, key: &str) -> Result<Seal> {
    let bytes = STANDARD.decode(key.trim()).map_err(|_| PluginError::BadSignature)?;
    let pair = Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| PluginError::BadSignature)?;
    Ok(Seal { key: STANDARD.encode(pair.public_key()), signature: STANDARD.encode(pair.sign(&message(sums))) })
}

/// Makes the file of a plugin from a folder with its `plugin.json`, its `plugin.wasm` and its models, and reads it back.
pub fn pack(folder: &Path, out: &Path, key: Option<&str>) -> Result<Package> {
    let manifest = fs::read(folder.join(MANIFEST)).map_err(|_| no("there is no plugin.json in the folder"))?;
    let manifest = Manifest::read(&manifest)?;
    let mut names = vec![MANIFEST.to_owned()];
    names.extend(manifest.runs().then(|| CODE.to_owned()));
    names.extend(manifest.models.iter().cloned());
    let full = |_| no("the file was not written");
    let mut sums = BTreeMap::new();
    let mut zip = ZipWriter::new(BufWriter::new(File::create(out)?));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true);
    for name in &names {
        let path = folder.join(name);
        let open = || File::open(&path).map_err(|_| no(format!("{name} is not in the folder")));
        sums.insert(name.clone(), sum(open()?)?);
        zip.start_file(name.as_str(), options).map_err(full)?;
        std::io::copy(&mut open()?, &mut zip)?;
    }
    if let Some(key) = key {
        zip.start_file(SEAL, options).map_err(full)?;
        serde_json::to_writer(&mut zip, &seal(&sums, key)?).map_err(|_| no("the signature was not written"))?;
    }
    zip.finish().map_err(full)?.flush()?;
    Package::open(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Kind;
    use crate::manifest::tests::manifest;

    /// The smallest module there is.
    pub(crate) const EMPTY: &[u8] = b"\0asm\x01\0\0\0";

    pub(crate) fn folder(manifest: &Manifest, code: &[u8]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(MANIFEST), serde_json::to_vec(manifest).unwrap()).unwrap();
        if manifest.runs() {
            fs::write(dir.path().join(CODE), code).unwrap();
        }
        dir
    }

    /// A package with these files, whatever they are.
    fn raw(files: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = ZipWriter::new(File::create(file.path()).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        file
    }

    #[test]
    fn a_signed_plugin_is_of_its_author_and_a_changed_one_is_of_nobody() {
        let (dir, key) = (folder(&manifest(), EMPTY), new_key().unwrap());
        let out = dir.path().join("cut.cueplugin");
        assert_eq!(pack(dir.path(), &out, None).unwrap().author, None);
        let author = pack(dir.path(), &out, Some(&key)).unwrap().author.unwrap();
        assert_eq!(pack(dir.path(), &out, Some(&key)).unwrap().author.unwrap(), author);
        assert_ne!(pack(dir.path(), &out, Some(&new_key().unwrap())).unwrap().author.unwrap(), author);

        // The same signature over another code.
        let text = serde_json::to_vec(&manifest()).unwrap();
        let sums =
            [(MANIFEST.to_owned(), sum(text.as_slice()).unwrap()), (CODE.to_owned(), sum(EMPTY).unwrap())].into();
        let sealed = serde_json::to_vec(&seal(&sums, &key).unwrap()).unwrap();
        let good = raw(&[(MANIFEST, &text), (CODE, EMPTY), (SEAL, &sealed)]);
        assert!(Package::open(good.path()).unwrap().author.is_some());
        let evil: Vec<u8> = [EMPTY, b"\0\x01x"].concat();
        let changed = raw(&[(MANIFEST, &text), (CODE, &evil), (SEAL, &sealed)]);
        assert!(matches!(Package::open(changed.path()), Err(PluginError::BadSignature)));
        assert!(matches!(
            Package::open(raw(&[(MANIFEST, &text), (CODE, EMPTY), (SEAL, b"{}")]).path()),
            Err(PluginError::BadSignature)
        ));
    }

    #[test]
    fn what_is_not_a_plugin_is_refused() {
        let text = serde_json::to_vec(&manifest()).unwrap();
        let models = Manifest {
            kinds: vec![Kind::Model],
            formats: vec![],
            needs: vec![],
            models: vec!["models/a.bin".into()],
            ..manifest()
        };
        let models = serde_json::to_vec(&models).unwrap();
        let large = vec![b' '; usize::try_from(LARGEST_TEXT).unwrap() + 1];
        type Files<'a> = Vec<(&'a str, &'a [u8])>;
        let cases: Vec<(&str, Files<'_>)> = vec![
            ("empty", vec![]),
            ("no code", vec![(MANIFEST, &text)]),
            ("not WebAssembly", vec![(MANIFEST, &text), (CODE, b"MZ")]),
            ("a path out of it", vec![(MANIFEST, &text), (CODE, EMPTY), ("../evil.sh", b"x")]),
            ("another file", vec![(MANIFEST, &text), (CODE, EMPTY), ("run.sh", b"x")]),
            ("a manifest too large", vec![(MANIFEST, &large), (CODE, EMPTY)]),
            ("a model that is missing", vec![(MANIFEST, &models)]),
            ("code in one of models", vec![(MANIFEST, &models), ("models/a.bin", b"x"), (CODE, EMPTY)]),
        ];
        for (what, files) in cases {
            assert!(matches!(Package::open(raw(&files).path()), Err(PluginError::NotAPlugin(_))), "{what}");
        }
        let text = tempfile::NamedTempFile::new().unwrap();
        fs::write(text.path(), "hello").unwrap();
        assert!(matches!(Package::open(text.path()), Err(PluginError::NotAPlugin(_))));
    }
}

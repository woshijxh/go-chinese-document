//! Minimal publisher key + signed package tool for the OpenIDEA marketplace.
//!
//! It mirrors `openidea-plugin keygen` / `pack` for the fields this plugin
//! uses: the manifest, `wasm`, `icon`/`icon-dark`, plus LICENSE/NOTICE/README.
//! The private key is a base64 32-byte Ed25519 seed; keep it secret.

use base64::Engine as _;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
const MANIFEST: &str = "plugin.toml";
const SIGNATURE: &str = "SIGNATURE.json";

#[derive(Deserialize)]
struct Manifest {
    id: String,
    version: String,
    #[serde(default)]
    wasm: Option<String>,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default, rename = "icon-dark")]
    icon_dark: Option<String>,
    #[serde(default)]
    contributes: Option<Contributes>,
}

#[derive(Deserialize)]
struct Contributes {
    #[serde(default)]
    settings: Option<Settings>,
}

#[derive(Deserialize)]
struct Settings {
    #[serde(default)]
    schema: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageSignature {
    publisher: String,
    key: String,
    signature: String,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("keygen") => keygen(&args[1..]),
        Some("pack") => pack(&args[1..]),
        _ => Err("usage: marketplace-tool keygen <key-file> | pack --dir DIR --key FILE --publisher ID [--out FILE]".into()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn keygen(args: &[String]) -> Result<(), String> {
    let [file] = args else {
        return Err("usage: marketplace-tool keygen <key-file>".into());
    };
    if Path::new(file).exists() {
        return Err(format!("{file} exists; refusing to overwrite a publisher key"));
    }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| format!("random: {e}"))?;
    let key = SigningKey::from_bytes(&seed);
    fs::write(file, B64.encode(seed)).map_err(|e| format!("{file}: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(file, fs::Permissions::from_mode(0o600));
    }
    println!("public key: {}", B64.encode(key.verifying_key().to_bytes()));
    println!("keep {file} secret and back it up; add the public key to the marketplace publisher entry");
    Ok(())
}

fn pack(args: &[String]) -> Result<(), String> {
    let mut dir = PathBuf::from(".");
    let mut key_file = None;
    let mut publisher = None;
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                i += 1;
                dir = PathBuf::from(args.get(i).ok_or("--dir needs a value")?);
            }
            "--key" => {
                i += 1;
                key_file = Some(args.get(i).ok_or("--key needs a value")?.clone());
            }
            "--publisher" => {
                i += 1;
                publisher = Some(args.get(i).ok_or("--publisher needs a value")?.clone());
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).ok_or("--out needs a value")?));
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 1;
    }
    let key_file = key_file.ok_or("--key is required")?;
    let publisher = publisher.ok_or("--publisher is required")?;
    let manifest: Manifest = toml::from_str(
        &fs::read_to_string(dir.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?,
    )
    .map_err(|e| format!("{MANIFEST}: {e}"))?;
    if !manifest.id.starts_with(&format!("{publisher}.")) {
        return Err(format!(
            "publisher {publisher:?} may only sign plugins named {publisher}.*"
        ));
    }

    let mut referenced = Vec::new();
    for path in [&manifest.wasm, &manifest.icon, &manifest.icon_dark]
        .into_iter()
        .flatten()
    {
        referenced.push(PathBuf::from(path));
    }
    if let Some(schema) = manifest
        .contributes
        .as_ref()
        .and_then(|contributes| contributes.settings.as_ref())
        .and_then(|settings| settings.schema.as_ref())
    {
        referenced.push(PathBuf::from(schema));
    }
    let digest = package_hash(&dir, &referenced).map_err(|e| e.to_string())?;

    let seed = B64
        .decode(fs::read_to_string(&key_file).map_err(|e| format!("{key_file}: {e}"))?.trim())
        .map_err(|e| format!("key file: {e}"))?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| "key file: expected a 32-byte key".to_string())?;
    let key = SigningKey::from_bytes(&seed);
    let message = format!("openidea-plugin/1\n{}\n{}\n{digest}", manifest.id, manifest.version);
    let signature = key.sign(message.as_bytes());
    let signature = PackageSignature {
        publisher,
        key: B64.encode(key.verifying_key().to_bytes()),
        signature: B64.encode(signature.to_bytes()),
    };

    let mut pack_files = referenced;
    for license in [
        "LICENSE",
        "LICENSE.md",
        "LICENSE.txt",
        "NOTICE",
        "NOTICE.md",
        "COPYING",
        "README.md",
    ] {
        if dir.join(license).is_file() {
            pack_files.push(PathBuf::from(license));
        }
    }
    for license in [
        "third_party/beego/LICENSE",
        "third_party/chi/LICENSE",
        "third_party/cobra/LICENSE.txt",
        "third_party/echo/LICENSE",
        "third_party/ent/LICENSE",
        "third_party/fiber/LICENSE",
        "third_party/gin/LICENSE",
        "third_party/go-redis/LICENSE",
        "third_party/goravel/LICENSE",
        "third_party/gorm/LICENSE",
        "third_party/hertz/LICENSE",
        "third_party/hertz/licenses/LICENSE-echo.txt",
        "third_party/hertz/licenses/LICENSE-fasthttp.txt",
        "third_party/hertz/licenses/LICENSE-fsnotify",
        "third_party/hertz/licenses/LICENSE-gin.txt",
        "third_party/hertz/licenses/LICENSE-go-version.txt",
        "third_party/hertz/licenses/LICENSE-protobuf.txt",
        "third_party/hertz/licenses/LICENSE-protoreflect.txt",
        "third_party/hertz/licenses/LICENSE-sprig.txt",
        "third_party/hertz/licenses/LICENSE-yaml.txt",
        "third_party/hertz/NOTICE",
        "third_party/laravel-go/LICENSE.md",
        "third_party/logrus/LICENSE",
        "third_party/mongo-driver/LICENSE",
        "third_party/mongo-driver/THIRD-PARTY-NOTICES",
        "third_party/openidea-sdk/LICENSE",
        "third_party/pgx/LICENSE",
        "third_party/sqlx/LICENSE",
        "third_party/testify/LICENSE",
        "third_party/uuid/LICENSE",
        "third_party/validator/LICENSE",
        "third_party/viper/LICENSE",
        "third_party/zap/LICENSE",
    ] {
        let path = PathBuf::from(license);
        if dir.join(&path).is_file() {
            pack_files.push(path);
        }
    }
    let out = out.unwrap_or_else(|| PathBuf::from(format!("{}-{}.oiplugin", manifest.id, manifest.version)));

    let file = File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut names = std::iter::once(PathBuf::from(MANIFEST))
        .chain(pack_files)
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    for relative in names {
        let name = relative.to_string_lossy().replace('\\', "/");
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(&fs::read(dir.join(&relative)).map_err(|e| format!("{}: {e}", relative.display()))?)
            .map_err(|e| e.to_string())?;
    }
    zip.start_file(SIGNATURE, options).map_err(|e| e.to_string())?;
    zip.write_all(serde_json::to_string_pretty(&signature).map_err(|e| e.to_string())?.as_bytes())
        .map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;

    println!("-> {} (signed by {})", out.display(), signature.publisher);
    Ok(())
}

fn package_hash(dir: &Path, files: &[PathBuf]) -> std::io::Result<String> {
    let mut all = files.to_vec();
    all.push(PathBuf::from(MANIFEST));
    all.sort();
    all.dedup();
    let mut hasher = blake3::Hasher::new();
    for relative in all {
        hasher.update(hashed_path(&relative).as_bytes());
        hasher.update(&[0]);
        hasher.update_reader(File::open(dir.join(&relative))?)?;
        hasher.update(&[0]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn hashed_path(relative: &Path) -> String {
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

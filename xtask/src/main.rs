//! mime2's development tasks, run with `cargo xtask <task>`:
//!
//! - `fetch`: download IANA's media types registry into `assets/`.
//! - `generate`: write `src/`'s type modules and `src/registry.rs` from `assets/`.
//! - `update`: `fetch`, then `generate`.
//!
//! `generate` refuses to remove a media type, as that would remove a public
//! constant, a breaking change, unless given `--allow-removals`.
//! `.github/workflows/update-media-types.yml` runs `update` every week.

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// The top-level types: each has a CSV in `assets/` and a module in `src/`,
/// which `src/lib.rs` declares. `fetch` fails if IANA's registry has a type that
/// is in neither this list nor `NOT_GENERATED`, so a new one isn't missed.
const TYPES: &[&str] = &[
    "application",
    "audio",
    "font",
    "haptics",
    "image",
    "message",
    "model",
    "multipart",
    "text",
    "video",
];

/// Top-level types IANA lists but which have no media types: `example` is only
/// for documentation (RFC 4735).
const NOT_GENERATED: &[&str] = &["example"];

/// Constants whose name changed, kept as deprecated aliases so code using the
/// old name still builds: (type, old name, subtype). Constants were once named
/// from IANA's Name column, which IANA corrected for these from
/// `application/jwk-set+jwt` to `jwk-set+jwt`; they're now named from the
/// subtype, which IANA doesn't change.
const RENAMED: &[(&str, &str, &str)] = &[
    ("application", "APPLICATION_JWK_SET_JWT", "jwk-set+jwt"),
    (
        "application",
        "APPLICATION_RESOLVE_RESPONSE_JWT",
        "resolve-response+jwt",
    ),
    (
        "application",
        "APPLICATION_TRUST_CHAIN_JSON",
        "trust-chain+json",
    ),
    (
        "application",
        "APPLICATION_TRUST_MARK_DELEGATION_JWT",
        "trust-mark-delegation+jwt",
    ),
    (
        "application",
        "APPLICATION_TRUST_MARK_JWT",
        "trust-mark+jwt",
    ),
];

const REGISTRY: &str = "https://www.iana.org/assignments/media-types/";

/// IANA once refused requests without a User-Agent, so `fetch` always sends one.
const USER_AGENT: &str = "mime2-updater (+https://github.com/JonathanWoollett-Light/mime2)";

/// The first line of every CSV in IANA's registry.
const HEADER: &str = "Name,Template,Reference";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let allow_removals = args.iter().any(|a| a == "--allow-removals");
    let task = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(String::as_str);
    let result = match task {
        Some("fetch") => fetch(),
        Some("generate") => generate(allow_removals),
        Some("update") => fetch().and_then(|()| generate(allow_removals)),
        _ => Err("usage: cargo xtask <fetch|generate|update> [--allow-removals]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The repository's root, above `xtask/`.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is in the repository")
        .to_path_buf()
}

/// Downloads `url` with curl, which GitHub's runners, macOS and Windows 10 and
/// later all have. It retries transient failures (timeouts, 429 and 5xx), and
/// `--fail` makes any other error status an error.
fn download(url: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--retry", "3", "--max-time", "120"])
        .args(["--user-agent", USER_AGENT, url])
        .output()
        .map_err(|e| format!("couldn't run curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("downloading {url}: {}", stderr.trim()));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("{url} isn't UTF-8: {e}"))
}

/// Downloads every type's CSV, checks each looks like IANA's, and only then
/// writes them to `assets/`, so a failure changes nothing.
fn fetch() -> Result<(), String> {
    let index = download(&format!("{REGISTRY}media-types.xml"))?;
    let listed: BTreeSet<&str> = index
        .split("<registry id=\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .collect();
    let unknown: Vec<&str> = listed
        .iter()
        .copied()
        .filter(|t| !TYPES.contains(t) && !NOT_GENERATED.contains(t))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "IANA lists new top-level types: {}. Add each to TYPES in xtask/src/main.rs \
             and as a module in src/lib.rs",
            unknown.join(", ")
        ));
    }
    if let Some(missing) = TYPES.iter().find(|t| !listed.contains(*t)) {
        return Err(format!("IANA no longer lists the type {missing}"));
    }

    let mut csvs = Vec::new();
    for ttype in TYPES {
        let url = format!("{REGISTRY}{ttype}.csv");
        let body = download(&url)?;
        let first = body.lines().next().unwrap_or_default().trim_end();
        if first.trim_start_matches('\u{feff}') != HEADER {
            return Err(format!(
                "{url} doesn't start with {HEADER:?}, so it isn't IANA's CSV: {first:?}"
            ));
        }
        // IANA's CSVs end their lines with CRLF: LF, as the repository's other
        // files, so the CSVs don't change with the platform they're fetched on.
        csvs.push((ttype, body.replace("\r\n", "\n")));
    }
    let assets = root().join("assets");
    fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
    for (ttype, body) in csvs {
        let path = assets.join(format!("{ttype}.csv"));
        fs::write(&path, body).map_err(|e| format!("writing {}: {e}", path.display()))?;
    }
    eprintln!("Downloaded {} CSVs into assets/", TYPES.len());
    Ok(())
}

/// A media type, from a row of a CSV.
struct Entry {
    name: String,
    subtype: String,
    reference: String,
    identifier: String,
}

/// The name of a media type's constant, from its subtype: `vnd.ms-excel` is
/// `VND_MS_EXCEL`. Not from IANA's Name column, which can carry notes, such as
/// `font-woff - DEPRECATED in favor of font/woff`, and which IANA sometimes
/// corrects.
fn identifier(subtype: &str) -> String {
    let mut identifier = subtype.replace(['+', '/', '-', '.'], "_").to_uppercase();
    if identifier.starts_with(|c: char| c.is_ascii_digit()) {
        identifier.insert(0, '_');
    }
    identifier
}

/// Text from the registry, escaped for Markdown in a doc comment.
fn markdown(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\\' | '[' | ']' | '*' | '_' | '`' => {
                escaped.push('\\');
                escaped.push(c);
            }
            '\r' | '\n' => escaped.push(' '),
            c => escaped.push(c),
        }
    }
    escaped
}

/// Reads and checks a type's CSV.
fn read_entries(ttype: &str, path: &Path) -> Result<Vec<Entry>, String> {
    let mut reader =
        csv::Reader::from_path(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut entries = Vec::new();
    let mut identifiers = BTreeSet::new();
    let mut subtypes = BTreeSet::new();
    for record in reader.records() {
        let record = record.map_err(|e| format!("{}: {e}", path.display()))?;
        let field = |i| record.get(i).unwrap_or_default().trim().to_string();
        let (name, template, reference) = (field(0), field(1), field(2));
        let context = || format!("{}, {name:?}", path.display());
        let Some((template_type, subtype)) = template.split_once('/') else {
            return Err(format!(
                "{}: template {template:?} isn't type/subtype",
                context()
            ));
        };
        if template_type != ttype {
            return Err(format!(
                "{}: template {template:?} isn't a {ttype} type",
                context()
            ));
        }
        if subtype.is_empty() || subtype.contains(['/', '"', '\\']) {
            return Err(format!("{}: unexpected subtype {subtype:?}", context()));
        }
        let identifier = identifier(subtype);
        let valid = identifier.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && identifier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(format!(
                "{}: {identifier:?} isn't a Rust identifier",
                context()
            ));
        }
        if !identifiers.insert(identifier.clone()) {
            return Err(format!(
                "{}: a second media type named {identifier}",
                context()
            ));
        }
        if !subtypes.insert(subtype.to_string()) {
            return Err(format!("{}: a second {template}", context()));
        }
        entries.push(Entry {
            subtype: subtype.to_string(),
            name,
            reference,
            identifier,
        });
    }
    if entries.is_empty() {
        return Err(format!("{} has no media types", path.display()));
    }
    Ok(entries)
}

/// The subtypes of a generated module in `src/` now.
fn existing_subtypes(path: &Path) -> BTreeSet<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once("essence: \"").map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_once('"').map(|(essence, _)| essence))
        .filter_map(|essence| essence.split_once('/').map(|(_, subtype)| subtype))
        .map(str::to_string)
        .collect()
}

/// The constants a generated module in `src/` has now.
fn existing_identifiers(path: &Path) -> BTreeSet<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub const "))
        .filter_map(|rest| rest.split(':').next())
        .map(str::to_string)
        .collect()
}

/// A type's module: a constant for each media type, then the deprecated
/// aliases, (old name, constant), of those `RENAMED`.
fn module(ttype: &str, entries: &[Entry], aliases: &[(&str, &str)]) -> String {
    let mut out = format!(
        "//! Media types for the {ttype} type.\n\
         //!\n\
         //! Generated by `cargo xtask generate` from `assets/{ttype}.csv`, IANA's registry: \
         don't edit it by hand.\n\
         // The docs are IANA's names and references as IANA publishes them.\n\
         #![allow(clippy::doc_markdown, rustdoc::bare_urls)]\n\
         \n\
         use crate::Mime;\n"
    );
    for entry in entries {
        let Entry {
            name,
            subtype,
            reference,
            identifier,
        } = entry;
        let _ = write!(out, "\n/// `{ttype}/{subtype}`\n");
        if name != subtype {
            let _ = write!(out, "///\n/// {}\n", markdown(name));
        }
        if !reference.is_empty() {
            let _ = write!(out, "///\n/// Reference: {}\n", markdown(reference));
        }
        let essence = format!("{ttype}/{subtype}");
        let _ = writeln!(
            out,
            "pub const {identifier}: Mime = Mime {{ essence: {essence:?} }};"
        );
    }
    for (old, new) in aliases {
        let _ = write!(
            out,
            "\n/// The old name of [`{new}`].\n\
             #[deprecated(note = \"renamed to {new}\")]\n\
             pub const {old}: Mime = {new};\n"
        );
    }
    out
}

/// `src/registry.rs`: `ALL`, every media type, sorted as `Mime`'s `Ord` sorts
/// them, by their `type/subtype` ignoring ASCII case, and a perfect hash of
/// them, which `FromStr` looks them up in. Fails if two differ only in case,
/// which `FromStr` couldn't tell apart.
fn registry(types: &BTreeMap<&str, Vec<Entry>>) -> Result<String, String> {
    let mut all: Vec<(String, String, String)> = Vec::new();
    for (ttype, entries) in types {
        for Entry {
            subtype,
            identifier,
            ..
        } in entries
        {
            let essence = format!("{ttype}/{subtype}");
            let path = format!("crate::{ttype}::{identifier}");
            all.push((essence.to_ascii_lowercase(), essence, path));
        }
    }
    all.sort();
    if let Some(pair) = all.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(format!(
            "{} and {} differ only in case",
            pair[0].1, pair[1].1
        ));
    }
    let mut out = String::from(
        "//! Every media type in the registry.\n\
         //!\n\
         //! Generated by `cargo xtask generate` from `assets/`: don't edit it by hand.\n\
         #![allow(clippy::used_underscore_items)]\n\
         \n\
         use crate::Mime;\n\
         \n\
         /// Every media type in IANA's registry, in order: sorted by `type/subtype`\n\
         /// ignoring ASCII case, as [`Mime`]'s [`Ord`] sorts them.\n\
         ///\n\
         /// ```\n\
         /// assert!(mime2::ALL.contains(&mime2::text::PLAIN));\n\
         /// assert!(mime2::ALL.windows(2).all(|pair| pair[0] < pair[1]));\n\
         /// ```\n\
         pub const ALL: &[Mime] = &[\n",
    );
    for (_, _, path) in &all {
        let _ = writeln!(out, "    {path},");
    }
    out.push_str("];\n");

    let essences: Vec<&str> = all.iter().map(|(_, essence, _)| essence.as_str()).collect();
    let table = perfect_hash(&essences)?;
    let _ = write!(
        out,
        "\n/// `FromStr`'s perfect hash of [`ALL`]: see `find` in `src/lib.rs`.\n\
         pub(crate) const BUCKETS: u64 = {};\n\
         pub(crate) static DISPLACEMENTS: [u32; {}] = {:?};\n\
         pub(crate) static SLOTS: [u16; {}] = {:?};\n",
        table.displacements.len(),
        table.displacements.len(),
        table.displacements,
        table.slots.len(),
        table.slots,
    );
    Ok(out)
}

/// FNV-1a of `bytes`, ASCII-lowercased. `src/lib.rs` has the same function,
/// and its tests check every media type is found.
fn hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// splitmix64's finaliser, as in `src/lib.rs`.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A perfect hash of the keys, by hash and displace: a key's hash picks a
/// bucket by its upper half, and the bucket's displacement `d` puts each of
/// its keys in a slot of its own, `mix(hash ^ d)`'s low bits. `slots` holds
/// each slot's key's index, or `u16::MAX` for none.
struct PerfectHash {
    displacements: Vec<u32>,
    slots: Vec<u16>,
}

// The keys are under u16::MAX, which is checked, and the buckets and slots
// fewer still, so the casts lose nothing.
#[allow(clippy::cast_possible_truncation)]
fn perfect_hash(keys: &[&str]) -> Result<PerfectHash, String> {
    if keys.len() >= usize::from(u16::MAX) {
        return Err(format!(
            "{} media types are too many for u16 slots",
            keys.len()
        ));
    }
    let hashes: Vec<u64> = keys.iter().map(|key| hash(key.as_bytes())).collect();
    let buckets = (keys.len() / 4).max(1);
    let size = (keys.len() + keys.len() / 4).next_power_of_two();
    let mask = size as u64 - 1;
    let mut members = vec![Vec::new(); buckets];
    for (index, hash) in hashes.iter().enumerate() {
        members[((hash >> 32) % buckets as u64) as usize].push(index);
    }
    // The fullest buckets first, while most slots are free.
    let mut order: Vec<usize> = (0..buckets).collect();
    order.sort_by_key(|&bucket| std::cmp::Reverse(members[bucket].len()));
    let mut displacements = vec![0; buckets];
    let mut slots = vec![u16::MAX; size];
    for bucket in order {
        let mut displacement: u32 = 0;
        loop {
            let positions: Vec<usize> = members[bucket]
                .iter()
                .map(|&index| (mix(hashes[index] ^ u64::from(displacement)) & mask) as usize)
                .collect();
            let free = positions.iter().enumerate().all(|(i, &position)| {
                slots[position] == u16::MAX && !positions[..i].contains(&position)
            });
            if free {
                for (&index, &position) in members[bucket].iter().zip(&positions) {
                    slots[position] = index as u16;
                }
                displacements[bucket] = displacement;
                break;
            }
            displacement = displacement
                .checked_add(1)
                .ok_or("found no perfect hash of the media types")?;
        }
    }
    Ok(PerfectHash {
        displacements,
        slots,
    })
}

/// `code`, formatted by rustfmt, as `cargo fmt` would.
fn rustfmt(code: &str) -> Result<String, String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2021", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't run rustfmt: {e}"))?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    // Written from another thread, so rustfmt's output can't fill its pipe
    // while this one is still writing.
    let output = std::thread::scope(|scope| {
        scope.spawn(move || stdin.write_all(code.as_bytes()));
        child.wait_with_output()
    })
    .map_err(|e| format!("running rustfmt: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("rustfmt failed on the generated code: {stderr}"));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

/// Writes `src/` from `assets/`, after checking every CSV.
fn generate(allow_removals: bool) -> Result<(), String> {
    let root = root();
    let src = root.join("src");
    let lib = fs::read_to_string(src.join("lib.rs")).map_err(|e| format!("src/lib.rs: {e}"))?;

    let mut types = BTreeMap::new();
    let mut aliases = BTreeMap::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for &ttype in TYPES {
        if !lib.contains(&format!("pub mod {ttype};")) {
            return Err(format!("src/lib.rs doesn't declare `pub mod {ttype};`"));
        }
        let entries = read_entries(ttype, &root.join("assets").join(format!("{ttype}.csv")))?;
        let module_path = src.join(format!("{ttype}.rs"));
        let before = existing_identifiers(&module_path);
        let subtypes_before = existing_subtypes(&module_path);
        let mut after: BTreeSet<&str> = entries.iter().map(|e| e.identifier.as_str()).collect();
        // A renamed constant's alias, while its media type is registered.
        let mut type_aliases = Vec::new();
        for &(_, old, subtype) in RENAMED.iter().filter(|(t, ..)| *t == ttype) {
            if let Some(entry) = entries.iter().find(|e| e.subtype == subtype) {
                if !after.insert(old) {
                    return Err(format!("RENAMED's {ttype}::{old} is a media type's name"));
                }
                type_aliases.push((old, entry.identifier.clone()));
            }
        }
        aliases.insert(ttype, type_aliases);
        for entry in &entries {
            if !subtypes_before.contains(&entry.subtype) {
                added.push(format!("{ttype}/{}", entry.subtype));
            }
        }
        for identifier in &before {
            if !after.contains(identifier.as_str()) {
                removed.push(format!("{ttype}::{identifier}"));
            }
        }
        types.insert(ttype, entries);
    }
    if !removed.is_empty() && !allow_removals {
        return Err(format!(
            "IANA's registry no longer has {}: removing their constants is a breaking \
             change. Rerun with --allow-removals to remove them",
            removed.join(", ")
        ));
    }

    // Every file is formatted before any is written, so a failure changes nothing.
    let mut files = Vec::new();
    for (ttype, entries) in &types {
        let type_aliases: Vec<(&str, &str)> = aliases[ttype]
            .iter()
            .map(|(old, new)| (*old, new.as_str()))
            .collect();
        let code = module(ttype, entries, &type_aliases);
        files.push((format!("{ttype}.rs"), rustfmt(&code)?));
    }
    files.push(("registry.rs".to_string(), rustfmt(&registry(&types)?)?));
    for (name, code) in files {
        fs::write(src.join(&name), code).map_err(|e| format!("writing src/{name}: {e}"))?;
    }

    // A Markdown summary on stdout, for the update's pull request.
    let total: usize = types.values().map(Vec::len).sum();
    println!(
        "{total} media types, {} added, {} removed.",
        added.len(),
        removed.len()
    );
    for (heading, list) in [("Added", &added), ("Removed", &removed)] {
        if !list.is_empty() {
            println!("\n{heading}:\n");
            for item in list {
                println!("- `{item}`");
            }
        }
    }
    Ok(())
}

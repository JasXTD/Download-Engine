//! Read-only suggestions for the exact native-messaging origin in Browser setup.
use super::{Browser, BrowserSetup, unpacked_extension_id};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
use tokio_util::sync::CancellationToken;

const CHROME_STORE_ID: &str = "dedbmjfdofigmfigagjnjileiepfhnio";
const EDGE_STORE_ID: &str = "iajnaapofneomiabnmikpkafbikdbpil";
const PREF_LIMIT: u64 = 16 * 1024 * 1024;
const MANIFEST_LIMIT: u64 = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionSource {
    ChromeStore,
    EdgeStore,
    Unpacked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedExtension {
    pub id: String,
    pub version: String,
    pub source: ExtensionSource,
    pub profile: String,
    pub folder: PathBuf,
}

impl BrowserSetup {
    pub fn detected_extensions(
        &self,
        browser: Browser,
        cancel: &CancellationToken,
    ) -> Vec<DetectedExtension> {
        self.profile_root(browser).map_or_else(Vec::new, |root| {
            detect(&root, &self.extension_folder(browser), browser, cancel)
        })
    }
}

// Deserialize only the extensions.settings subtree of the browser's preferences.
#[derive(Default, Deserialize)]
struct Preferences {
    #[serde(default)]
    extensions: ExtensionPreferences,
}
#[derive(Default, Deserialize)]
struct ExtensionPreferences {
    settings: Option<BTreeMap<String, Value>>,
}

fn settings(profile: &Path) -> Option<BTreeMap<String, Value>> {
    for name in ["Secure Preferences", "Preferences"] {
        let data = match bounded_read(&profile.join(name), PREF_LIMIT) {
            Ok(bytes) => bytes,
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                continue;
            }
            Err(_) => return None,
        };
        if let Some(settings) = serde_json::from_slice::<Preferences>(&data)
            .ok()?
            .extensions
            .settings
        {
            return Some(settings);
        }
    }
    None
}

fn bounded_read(path: &Path, limit: u64) -> anyhow::Result<Vec<u8>> {
    let file = crate::download_file::read_shared_regular(path)?;
    anyhow::ensure!(
        file.metadata()?.len() <= limit,
        "File exceeds discovery limit"
    );
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= limit, "File exceeds discovery limit");
    Ok(bytes)
}

fn plain_directory(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return false;
        }
    }
    meta.is_dir()
}

// Profile-supplied paths must never cause a network share or device to be opened.
fn local_directory(path: &Path) -> bool {
    if crate::download_file::validate_path(path).is_err() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return false;
        };
        let Prefix::Disk(letter) = prefix.kind() else {
            return false;
        };
        let root = [u16::from(letter), 58, 92, 0];
        // Removable, fixed and RAM disks are local.
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6) {
            return false;
        }
    }
    let ancestors: Vec<_> = path.ancestors().collect();
    ancestors.into_iter().rev().all(plain_directory)
}

fn profile_name(name: &str) -> bool {
    name == "Default"
        || name
            .strip_prefix("Profile ")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn enabled(record: &Value) -> bool {
    record.get("state").is_none_or(|v| v.as_i64() == Some(1))
        && record
            .get("disable_reasons")
            .is_none_or(|v| v.as_i64() == Some(0) || v.as_array().is_some_and(Vec::is_empty))
        && record
            .get("blacklist")
            .is_none_or(|v| v.as_bool() == Some(false))
        && ["blacklist_state", "blocklist_state"]
            .iter()
            .all(|k| record.get(k).is_none_or(|v| v.as_i64() == Some(0)))
}

fn extension_version(manifest: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(manifest).ok()?;
    let v = value.get("version")?.as_str()?;
    (v.len() <= 23
        && v.split('.').count() <= 4
        && v.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<u16>().is_ok()
        }))
    .then(|| v.to_owned())
}

// Check both the set of browser resources and their contents. A matching name,
// manifest, or background script alone cannot identify an unpacked extension.
type Files = BTreeMap<PathBuf, [u8; 32]>;
fn payload(root: &Path, expected: Option<&Files>, cancel: &CancellationToken) -> Option<Files> {
    let mut files = Files::new();
    let mut directories = vec![PathBuf::new()];
    let mut entries = 0;
    let mut remaining = 8 * 1024 * 1024;
    while let Some(subdir) = directories.pop() {
        let dir = root.join(&subdir);
        if !plain_directory(&dir) {
            return None;
        }
        for entry in fs::read_dir(dir).ok()? {
            entries += 1;
            if entries > 192 || cancel.is_cancelled() {
                return None;
            }
            let entry = entry.ok()?;
            let relative = subdir.join(entry.file_name());
            let kind = entry.file_type().ok()?;
            // Chrome can add this reserved directory when loading an extension.
            if relative == Path::new("_metadata") && kind.is_dir() {
                continue;
            }
            if kind.is_dir() && relative.components().count() <= 4 {
                if expected.is_some_and(|known| !known.keys().any(|f| f.starts_with(&relative))) {
                    return None;
                }
                directories.push(relative);
            } else if kind.is_file() {
                if expected.is_some_and(|known| !known.contains_key(&relative)) {
                    return None;
                }
                let bytes = bounded_read(&entry.path(), remaining.min(2 * 1024 * 1024)).ok()?;
                remaining -= bytes.len() as u64;
                let hash = Sha256::digest(bytes).into();
                if expected.is_some_and(|known| known[&relative] != hash) {
                    return None;
                }
                files.insert(relative, hash);
            } else {
                return None;
            }
        }
    }
    Some(files)
}

fn detect(
    root: &Path,
    bundled: &Path,
    browser: Browser,
    cancel: &CancellationToken,
) -> Vec<DetectedExtension> {
    let mut found = BTreeMap::new();
    if browser == Browser::Firefox || !local_directory(root) {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut profiles: Vec<_> = entries
        .take(4096)
        .flatten()
        .filter(|p| p.file_name().to_str().is_some_and(profile_name) && plain_directory(&p.path()))
        .collect();
    profiles.sort_by_key(|p| p.file_name());
    let reference = std::cell::OnceCell::new();
    for profile in profiles.iter().take(64) {
        if cancel.is_cancelled() {
            break;
        }
        let Some(records) = settings(&profile.path()) else {
            continue;
        };
        for (id, record) in records {
            if cancel.is_cancelled() {
                return Vec::new();
            }
            if found.contains_key(&id) || browser.extension_id(&id).is_err() || !enabled(&record) {
                continue;
            }
            let Some(path) = record["path"].as_str().map(Path::new) else {
                continue;
            };
            let (source, folder, version) = match record["location"].as_u64() {
                // Chromium's kInternal / external CRX installation locations.
                Some(1 | 2 | 3 | 6 | 7 | 9)
                    if id == CHROME_STORE_ID
                        || (browser == Browser::Edge && id == EDGE_STORE_ID) =>
                {
                    let mut parts = path.components();
                    if parts.next() != Some(Component::Normal(id.as_ref()))
                        || !matches!(parts.next(), Some(Component::Normal(_)))
                        || parts.next().is_some()
                    {
                        continue;
                    }
                    let folder = profile.path().join("Extensions").join(path);
                    if !local_directory(&folder) {
                        continue;
                    }
                    let Some(version) = bounded_read(&folder.join("manifest.json"), MANIFEST_LIMIT)
                        .ok()
                        .and_then(|b| extension_version(&b))
                    else {
                        continue;
                    };
                    let source = if id == CHROME_STORE_ID {
                        ExtensionSource::ChromeStore
                    } else {
                        ExtensionSource::EdgeStore
                    };
                    (source, folder, version)
                }
                // kUnpacked or kCommandLine. Unpacked records often omit the manifest.
                Some(4 | 8) => {
                    if !path.is_absolute()
                        || unpacked_extension_id(path) != id
                        || !local_directory(path)
                    {
                        continue;
                    }
                    let Some(manifest) =
                        bounded_read(&path.join("manifest.json"), MANIFEST_LIMIT).ok()
                    else {
                        continue;
                    };
                    if manifest
                        != include_bytes!("../../extension/manifest.chromium.json").as_slice()
                    {
                        continue;
                    }
                    let Some(known) = reference.get_or_init(|| {
                        local_directory(bundled)
                            .then(|| payload(bundled, None, cancel))
                            .flatten()
                    }) else {
                        continue;
                    };
                    if !payload(path, Some(known), cancel)
                        .is_some_and(|copy| copy.len() == known.len())
                    {
                        continue;
                    }
                    let Some(version) = extension_version(&manifest) else {
                        continue;
                    };
                    (ExtensionSource::Unpacked, path.to_owned(), version)
                }
                _ => continue,
            };
            found.insert(
                id.clone(),
                DetectedExtension {
                    id,
                    version,
                    source,
                    folder,
                    profile: profile.file_name().to_string_lossy().into_owned(),
                },
            );
        }
    }
    found.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write(path: &Path, data: impl AsRef<[u8]>) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    fn fixture_package(path: &Path) -> String {
        write(
            &path.join("manifest.json"),
            include_bytes!("../../extension/manifest.chromium.json"),
        );
        write(&path.join("background.js"), b"// fixture");
        write(&path.join("_locales/en/messages.json"), b"{}");
        unpacked_extension_id(path)
    }
    fn temp_path(temp: &tempfile::TempDir) -> PathBuf {
        // macOS can put TMPDIR underneath the /var symlink.
        #[cfg(unix)]
        return temp.path().canonicalize().unwrap();
        #[cfg(windows)]
        return temp.path().to_owned();
    }
    fn store(profile: &Path, id: &str) -> Value {
        let path = Path::new(id).join("3.20.1_0");
        write(
            &profile.join("Extensions").join(&path).join("manifest.json"),
            br#"{"version":"3.20.1"}"#,
        );
        json!({"path": path, "location":1, "state":1})
    }
    fn prefs(profile: &Path, file: &str, records: Value) {
        write(
            &profile.join(file),
            json!({"extensions":{"settings":records}}).to_string(),
        );
    }

    #[test]
    fn finds_store_and_separate_unpacked_copy_once_per_id() {
        let t = tempfile::tempdir().unwrap();
        let base = temp_path(&t);
        let root = base.join("User Data");
        let default = root.join("Default");
        let second = root.join("Profile 2");
        let bundled = base.join("Bundled");
        let other = base.join("Separate unpacked folder");
        let folder_id = fixture_package(&other);
        assert_ne!(fixture_package(&bundled), folder_id);
        prefs(
            &default,
            "Secure Preferences",
            json!({
                CHROME_STORE_ID: store(&default, CHROME_STORE_ID),
                &folder_id: {"path":other,"location":4,"disable_reasons":[]}
            }),
        );
        prefs(
            &second,
            "Preferences",
            json!({CHROME_STORE_ID:store(&second,CHROME_STORE_ID), EDGE_STORE_ID:store(&second,EDGE_STORE_ID)}),
        );
        write(
            &other.join("_metadata/generated.json"),
            b"browser-generated",
        );
        let cancel = CancellationToken::new();
        let chrome = detect(&root, &bundled, Browser::Chrome, &cancel);
        assert_eq!(chrome.len(), 2);
        let unpacked = chrome.iter().find(|e| e.id == folder_id).unwrap();
        assert_eq!(
            (&unpacked.folder, unpacked.source),
            (&other, ExtensionSource::Unpacked)
        );
        let web = chrome.iter().find(|e| e.id == CHROME_STORE_ID).unwrap();
        assert_eq!(
            (&*web.version, &*web.profile, web.source),
            ("3.20.1", "Default", ExtensionSource::ChromeStore)
        );
        assert_eq!(detect(&root, &bundled, Browser::Edge, &cancel).len(), 3);
        assert_eq!(detect(&root, &bundled, Browser::Brave, &cancel), chrome);
        assert!(detect(&root, &bundled, Browser::Firefox, &cancel).is_empty());
        cancel.cancel();
        assert!(detect(&root, &bundled, Browser::Chrome, &cancel).is_empty());
    }

    #[test]
    fn ignores_disabled_stale_forged_and_modified_extensions() {
        let t = tempfile::tempdir().unwrap();
        let base = temp_path(&t);
        let root = base.join("User Data");
        let profile = root.join("Default");
        let bundled = base.join("Bundle");
        fixture_package(&bundled);
        let other = base.join("Copy");
        let id = fixture_package(&other);
        let scan = || detect(&root, &bundled, Browser::Chrome, &CancellationToken::new());
        let record = store(&profile, CHROME_STORE_ID);
        prefs(&profile, "Preferences", json!({CHROME_STORE_ID: &record}));
        for disabled in [
            json!({"disable_reasons":[1]}),
            json!({"disable_reasons":8}),
            json!({"state":0}),
            json!({"blacklist_state":1}),
        ] {
            let mut stored = record.clone();
            stored
                .as_object_mut()
                .unwrap()
                .extend(disabled.as_object().unwrap().clone());
            prefs(
                &profile,
                "Secure Preferences",
                json!({CHROME_STORE_ID: stored}),
            );
            assert!(
                scan().is_empty(),
                "Disabled copy or stale settings selected"
            );
        }
        for invalid in [
            json!({CHROME_STORE_ID:{"location":4,"path":&other}}),
            json!({CHROME_STORE_ID:{"location":1,"path":"../elsewhere"}}),
            json!({CHROME_STORE_ID:{"location":1,"path":format!("{CHROME_STORE_ID}/missing")}}),
        ] {
            prefs(&profile, "Secure Preferences", invalid);
            assert!(scan().is_empty());
        }
        prefs(
            &profile,
            "Secure Preferences",
            json!({&id:{"location":4,"path":&other}}),
        );
        write(&other.join("background.js"), b"// different");
        assert!(scan().is_empty());
        fixture_package(&other);
        write(&other.join("extra.html"), b"<p>Unexpected page</p>");
        assert!(scan().is_empty());
        fs::remove_file(other.join("extra.html")).unwrap();
        fs::remove_file(other.join("_locales/en/messages.json")).unwrap();
        assert!(scan().is_empty());
        write(&profile.join("Secure Preferences"), b"{");
        assert!(scan().is_empty());
    }

    #[test]
    #[ignore = "uses the installed browser's disposable test profile"]
    fn matches_id_reported_by_a_live_browser() {
        let receipt: Value = serde_json::from_slice(
            &fs::read(std::env::var_os("DE_TEST_BROWSER_RECEIPT").unwrap()).unwrap(),
        )
        .unwrap();
        let bundled = PathBuf::from(std::env::var_os("DE_TEST_BROWSER_BUNDLE").unwrap());
        let browser = Browser::parse(&std::env::var("DE_TEST_BROWSER_NAME").unwrap()).unwrap();
        let results = detect(
            Path::new(receipt["profile"].as_str().unwrap()),
            &bundled,
            browser,
            &CancellationToken::new(),
        );
        assert_eq!(results.len(), 1, "{results:?}");
        assert_eq!(results[0].id, receipt["id"].as_str().unwrap());
        assert_eq!(
            results[0].folder,
            Path::new(receipt["folder"].as_str().unwrap())
        );
        assert_eq!(results[0].source, ExtensionSource::Unpacked);
    }
}

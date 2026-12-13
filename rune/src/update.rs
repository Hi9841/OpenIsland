use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

const SOURCE: Option<&str> = option_env!("OPENISLAND_RELEASE_REPO");
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const SETUP: &str = "OpenIsland-Setup.exe";
const LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Deserialize)]
struct Feed {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}
pub struct Package {
    pub version: Version,
    pub size: u64,
    url: String,
    hash: String,
}
impl Package {
    pub fn sample() -> Self {
        Self {
            version: Version::new(1, 1, 0),
            size: 7859191,
            url: String::new(),
            hash: String::new(),
        }
    }
    fn valid(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size
            && format!("sha256:{:x}", Sha256::digest(bytes)) == self.hash
    }
}
pub enum Status {
    Local,
    Checking(thread::JoinHandle<Result<Option<Package>>>),
    Current,
    Available(Package),
    Downloading(thread::JoinHandle<Result<PathBuf>>),
    Failed(&'static str),
}
type Result<T> = std::result::Result<T, &'static str>;
fn select(repo: &str, feed: Feed) -> Result<Option<Package>> {
    let tag = feed.tag_name;
    let version =
        Version::parse(tag.strip_prefix('v').unwrap_or(&tag)).map_err(|_| "Invalid version")?;
    if feed.draft
        || feed.prerelease
        || !version.pre.is_empty()
        || !version.build.is_empty()
        || version <= Version::parse(CURRENT).expect("Cargo package version")
    {
        return Ok(None);
    }
    let asset = feed
        .assets
        .into_iter()
        .find(|a| a.name == SETUP && (1..=LIMIT).contains(&a.size))
        .ok_or("Windows setup is missing")?;
    let hash = asset
        .digest
        .filter(|h| {
            h.strip_prefix("sha256:")
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        })
        .ok_or("Missing release checksum")?;
    Ok(Some(Package {
        version,
        size: asset.size,
        hash,
        url: format!("https://github.com/{repo}/releases/download/{tag}/{SETUP}"),
    }))
}
fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .https_only(true)
        .build()
        .into()
}
fn check(repo: &str) -> Result<Option<Package>> {
    let mut response = client()
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/latest"
        ))
        .header("User-Agent", "OpenIsland Windows")
        .call()
        .map_err(|error| match error {
            ureq::Error::StatusCode(404) => "No published release found on GitHub yet.",
            _ => "Could not reach GitHub",
        })?;
    let feed = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_json()
        .map_err(|_| "Invalid release details")?;
    select(repo, feed)
}
fn download(pkg: Package) -> Result<PathBuf> {
    let bytes = client()
        .get(&pkg.url)
        .header("User-Agent", "OpenIsland Windows")
        .call()
        .map_err(|_| "Download failed")?
        .body_mut()
        .with_config()
        .limit(pkg.size)
        .read_to_vec()
        .map_err(|_| "Incomplete download")?;
    if !pkg.valid(&bytes) {
        return Err("Checksum mismatch. Setup blocked");
    }
    cache(&pkg, &bytes)
}
fn cache(pkg: &Package, bytes: &[u8]) -> Result<PathBuf> {
    let dir = crate::storage().ok_or("No local storage")?.join("Updates");
    fs::create_dir_all(&dir).map_err(|_| "Cannot create update folder")?;
    let path = dir.join(format!(
        "OpenIsland-{}-{}.exe",
        pkg.version,
        &pkg.hash[7..19]
    ));
    if !path.exists() {
        use std::io::Write;
        let mut f = fs::File::create_new(&path).map_err(|_| "Cannot save setup")?;
        if f.write_all(bytes).is_err() {
            drop(f);
            let _ = fs::remove_file(&path);
            return Err("Cannot save setup");
        }
    }
    if !fs::read(&path).is_ok_and(|saved| pkg.valid(&saved)) {
        return Err("Remove the invalid cached setup and retry");
    }
    Ok(path)
}

pub struct Updates {
    pub status: Status,
    next: Instant,
}
impl Default for Updates {
    fn default() -> Self {
        Self {
            status: Status::Local,
            next: Instant::now(),
        }
    }
}
impl Updates {
    pub fn available(&self) -> bool {
        matches!(self.status, Status::Available(_))
    }
    pub fn installed() -> bool {
        static INSTALLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            std::env::current_exe().is_ok_and(|exe| exe.with_file_name("Uninstall.exe").is_file())
        });
        *INSTALLED
    }
    pub fn start(&mut self) {
        let Some(repo) = SOURCE else { return };
        self.status = match std::mem::replace(&mut self.status, Status::Local) {
            Status::Available(pkg) if !Self::installed() => {
                let url = pkg.url.replace(SETUP, "OpenIsland-win-x64.zip");
                if crate::platform::launch(&url) {
                    Status::Available(pkg)
                } else {
                    Status::Failed("Could not open your browser")
                }
            }
            Status::Available(pkg) => Status::Downloading(thread::spawn(move || download(pkg))),
            running @ (Status::Checking(_) | Status::Downloading(_)) => running,
            _ => {
                self.next = Instant::now() + Duration::from_secs(86400);
                Status::Checking(thread::spawn(move || check(repo)))
            }
        }
    }
    pub fn poll(&mut self, app: Option<&rune::AppHandle<crate::Island>>) -> bool {
        match &self.status {
            Status::Checking(h) if h.is_finished() => {}
            Status::Downloading(h) if h.is_finished() => {}
            Status::Local | Status::Current | Status::Failed(_)
                if SOURCE.is_some() && Instant::now() >= self.next =>
            {
                self.start();
                return true;
            }
            _ => return false,
        }
        self.status = match std::mem::replace(&mut self.status, Status::Local) {
            Status::Checking(job) => match job.join().unwrap_or(Err("Check interrupted")) {
                Ok(Some(pkg)) => Status::Available(pkg),
                Ok(None) => Status::Current,
                Err(msg) => Status::Failed(msg),
            },
            Status::Downloading(job) => match job.join().unwrap_or(Err("Download interrupted")) {
                Ok(path) if std::process::Command::new(&path).spawn().is_ok() => {
                    if let Some(app) = app {
                        app.quit()
                    }
                    Status::Current
                }
                Ok(_) => Status::Failed("Windows could not start setup"),
                Err(msg) => Status::Failed(msg),
            },
            idle => idle,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feed(tag: &str) -> Feed {
        Feed {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: SETUP.into(),
                size: 3,
                digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
            }],
        }
    }
    #[test]
    fn worker_result_is_delivered_once() {
        let mut updates = Updates {
            status: Status::Checking(thread::spawn(|| select("a/b", feed("v99.0.0")))),
            next: Instant::now(),
        };
        for _ in 0..100 {
            if updates.poll(None) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(updates.available());
        assert!(!updates.poll(None));
    }

    #[test]
    fn rejects_bad_assets() {
        for (name, size) in [("Other.exe", 3), (SETUP, 0), (SETUP, LIMIT + 1)] {
            let mut f = feed("99.0.0");
            f.assets[0].name = name.into();
            f.assets[0].size = size;
            assert!(select("a/b", f).is_err());
        }
    }
    #[test]
    fn stable_only() {
        for tag in [CURRENT, "v0.0.1", "v99.0.0-rc.1"] {
            assert!(select("a/b", feed(tag)).unwrap().is_none());
        }
        let mut draft = feed("v99.0.0");
        draft.draft = true;
        assert!(select("a/b", draft).unwrap().is_none());
    }
    #[test]
    fn checks_package() {
        let pkg = select("a/b", feed("v99.0.0")).unwrap().unwrap();
        assert_eq!(
            pkg.url,
            "https://github.com/a/b/releases/download/v99.0.0/OpenIsland-Setup.exe"
        );
        assert!(pkg.valid(b"abc"));
        assert!(!pkg.valid(b"abd"));
        assert!(!pkg.valid(b"ab"));
        let mut f = feed("v99.0.0");
        f.assets[0].digest = None;
        assert!(select("a/b", f).is_err());
        assert!(select("a/b", feed("../wrong")).is_err());
    }
}

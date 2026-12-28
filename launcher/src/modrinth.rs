use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha512};
use std::{fs, path::Path, time::Duration};

const API: &str = "https://api.modrinth.com/v2";

#[derive(Deserialize)]
pub struct Hit { pub project_id: String, pub title: String, pub description: String }
#[derive(Deserialize)]
struct Search { hits: Vec<Hit> }
#[derive(Deserialize)]
pub struct Version {
    pub project_id: String,
    pub version_type: String,
    pub files: Vec<File>,
    pub dependencies: Vec<Dep>,
}
#[derive(Deserialize)]
pub struct File { pub url: String, pub filename: String, pub primary: bool, pub hashes: Hashes }
#[derive(Deserialize)]
pub struct Hashes { pub sha512: String }
#[derive(Deserialize)]
pub struct Dep { pub project_id: Option<String>, pub dependency_type: String }

#[derive(Clone)]
pub struct Modrinth(Client);

impl Modrinth {
    pub fn new() -> Result<Self> {
        Ok(Self(Client::builder()
            .user_agent(concat!("vexil-launcher/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(60))
            .build()?))
    }

    pub fn search(&self, query: &str, mc: &str) -> Result<Vec<Hit>> {
        let facets = serde_json::to_string(&[
            ["categories:fabric".to_string()],
            [format!("versions:{mc}")],
            ["project_type:mod".to_string()],
        ])?;
        let res: Search = self.0.get(format!("{API}/search"))
            .query(&[("query", query), ("facets", &facets), ("limit", "20")])
            .send()?.error_for_status()?.json()?;
        Ok(res.hits)
    }

    /// Neueste passende Version, Releases bevorzugt.
    pub fn latest(&self, project: &str, mc: &str) -> Result<Option<Version>> {
        let games = serde_json::to_string(&[mc])?;
        let mut list: Vec<Version> = self.0.get(format!("{API}/project/{project}/version"))
            .query(&[("loaders", r#"["fabric"]"#), ("game_versions", &games)])
            .send()?.error_for_status()?.json()?;
        if list.is_empty() { return Ok(None); }
        let i = list.iter().position(|v| v.version_type == "release").unwrap_or(0);
        Ok(Some(list.swap_remove(i)))
    }

    /// Lädt die Hauptdatei, prüft SHA-512 und gibt den Dateinamen zurück.
    pub fn download(&self, v: &Version, dir: &Path) -> Result<String> {
        let f = v.files.iter().find(|f| f.primary).or(v.files.first()).context("keine Datei")?;
        let name = Path::new(&f.filename).file_name().and_then(|n| n.to_str())
            .context("ungültiger Dateiname")?;
        let bytes = self.0.get(&f.url).send()?.error_for_status()?.bytes()?;
        let hash: String = Sha512::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if hash != f.hashes.sha512 { bail!("Prüfsumme falsch: {name}"); }
        fs::create_dir_all(dir)?;
        let part = dir.join(format!("{name}.part"));
        fs::write(&part, &bytes)?;
        fs::rename(part, dir.join(name))?;
        Ok(name.to_string())
    }
}

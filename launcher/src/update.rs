use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

pub const VERSION: &str = match option_env!("VEXIL_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

#[derive(Deserialize, Clone)]
pub struct Release { pub tag_name: String, assets: Vec<Asset> }
#[derive(Deserialize, Clone)]
struct Asset { name: String, browser_download_url: String, digest: Option<String> }

fn client() -> Result<Client> {
    Ok(Client::builder().user_agent("vexil-launcher").timeout(Duration::from_secs(300)).build()?)
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').filter_map(|p| p.parse().ok()).collect()
}

/// GitHub Actions setzt GITHUB_REPOSITORY beim Bauen automatisch.
pub fn check() -> Result<Option<Release>> {
    let Some(repo) = option_env!("GITHUB_REPOSITORY") else { return Ok(None) };
    let res = client()?.get(format!("https://api.github.com/repos/{repo}/releases/latest")).send()?;
    if res.status() == 404 { return Ok(None); }
    let r: Release = res.error_for_status()?.json()?;
    Ok((parse(&r.tag_name) > parse(VERSION)).then_some(r))
}

pub fn install(r: &Release) -> Result<()> {
    let a = r.assets.iter().find(|a| a.name == "Vexil-Setup.exe").context("Setup fehlt im Release")?;
    let bytes = client()?.get(&a.browser_download_url).send()?.error_for_status()?.bytes()?;
    let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if a.digest.as_deref() != Some(format!("sha256:{hash}").as_str()) {
        bail!("Prüfsumme fehlt oder ist falsch");
    }
    let path = std::env::temp_dir().join("Vexil-Setup.exe");
    std::fs::write(&path, &bytes)?;
    std::process::Command::new(path).args(["/SILENT", "/NORESTART"]).spawn()?;
    Ok(())
}

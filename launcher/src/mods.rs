//! core-mods/ gehört dem Launcher, mods/ gehört dem Nutzer.
//! Core-Mods werden beim Spielstart über -Dfabric.addMods=<core-mods> geladen.
use crate::modrinth::Modrinth;
use anyhow::{Context, Result};
use std::{collections::HashSet, fs, path::PathBuf};

const CORE: &[&str] = &["sodium", "lithium", "ferrite-core", "immediatelyfast", "entityculling", "modernfix"];

fn instance(mc: &str) -> Result<PathBuf> {
    anyhow::ensure!(!mc.is_empty() && mc.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        && !mc.contains(".."), "ungültige Version");
    Ok(dirs::data_dir().context("kein Datenordner")?.join("Vexil/instances").join(mc))
}

/// Installiert Projekte samt Pflicht-Abhängigkeiten.
fn install(api: &Modrinth, mc: &str, dir: &PathBuf, roots: &[&str], seen: &mut HashSet<String>)
    -> Result<(HashSet<String>, Vec<String>)> {
    let mut queue: Vec<String> = roots.iter().map(|s| s.to_string()).collect();
    let (mut files, mut missing) = (HashSet::new(), Vec::new());
    while let Some(id) = queue.pop() {
        if seen.contains(&id) { continue; }
        let Some(v) = api.latest(&id, mc)? else { missing.push(id); continue };
        if !seen.insert(v.project_id.clone()) { continue; }
        files.insert(api.download(&v, dir)?);
        queue.extend(v.dependencies.into_iter()
            .filter(|d| d.dependency_type == "required")
            .filter_map(|d| d.project_id));
    }
    Ok((files, missing))
}

pub fn sync_core(api: &Modrinth, mc: &str) -> Result<String> {
    let dir = instance(mc)?.join("core-mods");
    let mut ids = HashSet::new();
    let (files, missing) = install(api, mc, &dir, CORE, &mut ids)?;
    // Alte Versionen erst entfernen, wenn alle Downloads geklappt haben.
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.ends_with(".jar") && !files.contains(&name) { fs::remove_file(e.path())?; }
    }
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(".projects"), ids.into_iter().collect::<Vec<_>>().join("\n"))?;
    Ok(if missing.is_empty() { format!("{} Core-Mods bereit", files.len()) }
       else { format!("{} bereit, für {mc} nicht verfügbar: {}", files.len(), missing.join(", ")) })
}

pub fn add_user_mod(api: &Modrinth, mc: &str, project: &str) -> Result<String> {
    let root = instance(mc)?;
    // Bereits als Core-Mod vorhandene Projekte nicht doppelt installieren.
    let mut seen: HashSet<String> = fs::read_to_string(root.join("core-mods/.projects"))
        .context("Bitte zuerst die Core-Mods synchronisieren")?
        .lines().map(String::from).collect();
    let (files, missing) = install(api, mc, &root.join("mods"), &[project], &mut seen)?;
    anyhow::ensure!(missing.is_empty(), "keine passende Version: {}", missing.join(", "));
    Ok(format!("{} Datei(en) installiert", files.len()))
}

use std::fmt;

use anyhow::{Context, Result};
use inquire::{InquireError, Select};
use serde::Deserialize;

use crate::config::paths;

pub const DEFAULT: &str = "umu-default";

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "TITLE")]
    title: Option<String>,
    #[serde(rename = "STORE")]
    store: Option<String>,
    #[serde(rename = "CODENAME")]
    codename: Option<String>,
    #[serde(rename = "UMU_ID")]
    umu_id: String,
    #[serde(rename = "COMMON ACRONYM (Optional)")]
    acronym: Option<String>,
    #[serde(rename = "NOTE (Optional)")]
    notes: Option<String>,
    #[serde(rename = "EXE_STRINGS (Optional)")]
    exe_string: Option<String>,
}

struct Game {
    id: String,
    entries: Vec<Entry>,
}

impl Game {
    fn title(&self) -> &str {
        self.entries
            .iter()
            .find_map(|e| e.title.as_deref())
            .unwrap_or("unknown title")
    }

    fn print_info(&self) {
        println!("{}  ({})", self.title(), self.id);
        if let Some(acronym) = self.entries.iter().find_map(|e| e.acronym.as_deref()) {
            println!("  acronym: {acronym}");
        }
        for e in &self.entries {
            let store = e.store.as_deref().unwrap_or("none");
            let codename = e.codename.as_deref().unwrap_or("none");
            println!("  {store}: {codename}");
            if let Some(exe) = &e.exe_string {
                println!("    exe: {exe}");
            }
            if let Some(notes) = &e.notes {
                println!("    note: {notes}");
            }
        }
    }
}

impl fmt::Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  ({})", self.title(), self.id)?;
        let mut stores: Vec<&str> = Vec::new();
        for store in self.entries.iter().filter_map(|e| e.store.as_deref()) {
            if store != "none" && !stores.contains(&store) {
                stores.push(store);
            }
        }
        if !stores.is_empty() {
            write!(f, "  [{}]", stores.join(", "))?;
        }
        Ok(())
    }
}

fn load(proton: &str) -> Result<Vec<Entry>> {
    let path = paths::protons_dir()?
        .join(proton)
        .join("protonfixes/umu-database.csv");
    csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(&path)
        .with_context(|| format!("couldn't open {}", path.display()))?
        .deserialize()
        .collect::<Result<_, _>>()
        .with_context(|| format!("couldn't parse {}", path.display()))
}

fn search(proton: &str, title: &str) -> Result<Vec<Game>> {
    let query = title.to_lowercase();
    let entries = load(proton)?;
    let mut ids: Vec<String> = Vec::new();
    for e in &entries {
        let matches = e
            .title
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains(&query));
        if matches && !ids.contains(&e.umu_id) {
            ids.push(e.umu_id.clone());
        }
    }
    let mut games: Vec<Game> = ids
        .into_iter()
        .map(|id| Game {
            id,
            entries: Vec::new(),
        })
        .collect();
    for e in entries {
        if let Some(game) = games.iter_mut().find(|g| g.id == e.umu_id) {
            game.entries.push(e);
        }
    }
    Ok(games)
}

pub fn pick(proton: &str, title: &str) -> Result<Option<String>> {
    let games = search(proton, title)?;
    if games.is_empty() {
        println!("no game-id found for {title:?}");
        return Ok(None);
    }
    match Select::new("game-id", games).prompt() {
        Ok(game) => {
            game.print_info();
            Ok(Some(game.id))
        }
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => {
            println!("no game-id selected");
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

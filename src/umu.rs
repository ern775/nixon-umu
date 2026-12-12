use std::fmt;

use anyhow::{Context, Result};
use inquire::{InquireError, Select};
use serde::{Deserialize, de::DeserializeOwned};

pub const DEFAULT: &str = "umu-default";

const API: &str = "https://umu.openwinecomponents.org/umu_api.php";

#[derive(Deserialize)]
struct Id {
    umu_id: String,
}

#[derive(Deserialize)]
struct Entry {
    title: Option<String>,
    acronym: Option<String>,
    store: Option<String>,
    codename: Option<String>,
    exe_string: Option<String>,
    notes: Option<String>,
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

fn get<T: DeserializeOwned>(key: &str, value: &str) -> Result<Vec<T>> {
    ureq::get(API)
        .query(key, value)
        .call()
        .context("couldn't reach the umu database")?
        .body_mut()
        .read_json()
        .context("unexpected response from the umu database")
}

fn search(title: &str) -> Result<Vec<Game>> {
    let mut ids: Vec<String> = Vec::new();
    for Id { umu_id } in get::<Id>("title", title)? {
        if !ids.contains(&umu_id) {
            ids.push(umu_id);
        }
    }
    ids.into_iter()
        .map(|id| {
            let entries = get("umu_id", &id)?;
            Ok(Game { id, entries })
        })
        .collect()
}

pub fn pick(title: &str) -> Result<Option<String>> {
    let games = search(title)?;
    if games.is_empty() {
        println!("no game-id found for {title:?}");
        return Ok(None);
    }
    match Select::new("game-id", games).prompt() {
        Ok(game) => {
            game.print_info();
            Ok(Some(game.id))
        }
        Err(InquireError::OperationCanceled | InquireError::OperationInterrupted) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

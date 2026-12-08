use anyhow::{Context, Result};
use std::path::Path;

/// Ensure a Wine prefix directory exists. Actual `wineboot` init happens
/// lazily on first launch through the chosen runner.
pub fn ensure_prefix_dir(prefix: &Path) -> Result<()> {
    std::fs::create_dir_all(prefix)
        .with_context(|| format!("failed to create prefix dir {}", prefix.display()))?;
    Ok(())
}

use super::app_settings::config_dir;
use crate::domain::exercises::ExerciseCatalog;
use anyhow::Context;
use std::{fs, io, path::Path};

pub(crate) fn load_exercise_catalog() -> anyhow::Result<ExerciseCatalog> {
    let path = config_dir().join("exercises.json");
    load_catalog_from(&path).with_context(|| format!("Конфигурация упражнений: {}", path.display()))
}

fn load_catalog_from(path: &Path) -> anyhow::Result<ExerciseCatalog> {
    let overrides = match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).context("неверный JSON каталога")?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Default::default(),
        Err(error) => return Err(error.into()),
    };
    ExerciseCatalog::new(overrides)
}

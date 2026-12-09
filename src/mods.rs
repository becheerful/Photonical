#[derive(Debug, Clone, serde::Deserialize)]
pub struct Mod {
    pub name: String,
    pub version: String,
    pub main_script: Option<String>,
}

pub fn read_mod_info(path: &str) -> ggez::GameResult<Mod> {
    let content = std::fs::read_to_string(path)?;
    toml::from_str(&content).map_err(|e| ggez::GameError::CustomError(e.to_string()))
}

use std::collections::{HashMap, HashSet};

use ggez::{GameError, GameResult};
use serde::Deserialize;

fn get_default_size() -> u16 {
    1
}

fn get_default_script() -> Option<String> {
    None
}

fn get_default_map() -> serde_json::Map<String, serde_json::Value> {
    serde_json::Map::new()
}

#[derive(Debug, Clone, Deserialize)]
pub struct BlockDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub editor_only: bool,
    pub texture: String,
    #[serde(default = "get_default_size")]
    pub size: u16,
    #[serde(default = "get_default_script")]
    pub script: Option<String>,
    #[serde(default = "get_default_map")]
    pub fields: serde_json::Map<String, serde_json::Value>,
    #[serde(default = "get_default_map")]
    pub net: serde_json::Map<String, serde_json::Value>,
    /// Position in the dynamically stitched texture atlas. \
    /// It's safe to use `.unwrap()` after the atlas is initialized.
    #[serde(skip)]
    pub uv: Option<ggez::graphics::Rect>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub texture: String,
    /// Position in the dynamically stitched texture atlas. \
    /// It's safe to use `.unwrap()` after the atlas is initialized.
    #[serde(skip)]
    pub uv: Option<ggez::graphics::Rect>,
}

#[derive(Debug)]
pub struct Registry {
    /// Matches the block ID with its position in `Vec<BlockDef>`.
    blocks_idx: HashMap<String, u32>,
    blocks: Vec<BlockDef>,
    items: HashMap<String, ItemDef>,
    mods: HashMap<String, crate::mods::Mod>,
}

impl Registry {
    pub fn new() -> GameResult<Self> {
        let mut r = Registry {
            blocks_idx: HashMap::new(),
            blocks: Vec::new(),
            items: HashMap::new(),
            mods: HashMap::new(),
        };

        r.load_data(".")?;
        r.load_mods_data()?;

        Ok(r)
    }

    pub fn load_data(&mut self, rel_path: &str) -> GameResult {
        self.register_mod(
            crate::mods::read_mod_info(&format!("{rel_path}/mod.toml"))?,
            rel_path,
        );

        let data_dir = std::path::PathBuf::from(format!("{rel_path}/resources/data"));

        load_defs_from_dir::<BlockDef>(data_dir.join("blocks").as_path(), |def| {
            self.register_block(def, rel_path)
        })?;

        load_defs_from_dir::<ItemDef>(data_dir.join("items").as_path(), |def| {
            self.register_item(def, rel_path)
        })?;

        Ok(())
    }

    fn load_mods_data(&mut self) -> GameResult {
        let mods_dir = std::path::Path::new("./mods/");
        if !mods_dir.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(mods_dir)? {
            let mod_path = entry?.path();
            if !mod_path.is_dir() {
                continue;
            }

            if let Some(path) = mod_path.to_str() {
                self.load_data(path)?;
            }
        }

        Ok(())
    }

    pub fn register_mod(&mut self, mut m: crate::mods::Mod, rel_path: &str) {
        if let Some(original) = m.main_script {
            m.main_script = Some(format!(r"{rel_path}/{original}"));
            self.mods.insert(m.name.clone(), m);
        }
    }

    pub fn register_block(&mut self, mut def: BlockDef, rel_path: &str) {
        let original = def.texture.clone();
        def.texture = format!(r"{rel_path}/{original}");

        if let Some(script) = &def.script {
            let original = script;
            def.script = Some(format!(r"{rel_path}/{original}"));
        }

        if self.blocks_idx.contains_key(&def.id) {
            let index = *self.blocks_idx.get(&def.id).unwrap() as usize;
            self.blocks[index] = def;
        } else {
            self.blocks_idx.insert(
                def.id.clone(),
                u32::try_from(self.blocks.len()).unwrap_or(u32::MAX),
            );
            self.blocks.push(def);
        }
    }

    pub fn register_item(&mut self, mut def: ItemDef, rel_path: &str) {
        let original = def.texture.clone();
        def.texture = format!(r"{rel_path}/{original}");
        self.items.entry(def.id.clone()).or_insert(def);
    }

    #[inline]
    pub fn get_block_directly(&self, index: u32) -> GameResult<&BlockDef> {
        self.blocks
            .get(index as usize)
            .ok_or(GameError::CustomError(
                "Block not found in registry".to_owned(),
            ))
    }

    pub fn get_all_blocks(&self) -> Vec<BlockDef> {
        self.blocks.clone()
    }

    #[inline]
    pub fn get_block_index(&self, id: &str) -> GameResult<u32> {
        self.blocks_idx
            .get(id)
            .ok_or(GameError::CustomError("Block ID not found".to_owned()))
            .copied()
    }
}

pub static REGISTRY: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();

pub fn registry() -> &'static Registry {
    REGISTRY.get().expect("Game registry not initialized")
}

fn load_defs_from_dir<T: serde::de::DeserializeOwned>(
    dir: &std::path::Path,
    mut register_fn: impl FnMut(T),
) -> GameResult {
    if !dir.exists() {
        return Ok(());
    }

    for entry in std::fs::read_dir(dir).map_err(|e| GameError::FilesystemError(e.to_string()))? {
        let entry = entry.map_err(|e| GameError::FilesystemError(e.to_string()))?;
        let path = entry.path();

        if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
            let content = std::fs::read_to_string(&path)
                .map_err(|e| GameError::FilesystemError(e.to_string()))?;
            let def: T = serde_json::from_str(&content)
                .map_err(|e| GameError::CustomError(e.to_string()))?;
            register_fn(def);
        }
    }

    Ok(())
}

pub fn get_paths(registry: &Registry) -> HashSet<String> {
    let mut texture_paths = HashSet::new();
    texture_paths.insert(crate::res::MISSING_TEX.to_string());

    for block in &registry.blocks {
        texture_paths.insert(block.texture.clone());
    }

    for item in registry.items.values() {
        texture_paths.insert(item.texture.clone());
    }

    texture_paths
}

pub fn gen_uv_cache(registry: &mut Registry, atlas: &crate::res::Atlas) -> GameResult {
    for block in registry.blocks.iter_mut() {
        block.uv = Some(*atlas.get_block_uv(block)?);
    }

    for item in registry.items.values_mut() {
        item.uv = Some(*atlas.get_item_uv(item)?)
    }

    Ok(())
}

pub fn link_scripts(
    registry: &Registry,
    script_engine: &mut crate::scripts::ScriptEngine,
) -> GameResult {
    for path in registry
        .mods
        .values()
        .filter_map(|m| m.main_script.clone())
        .collect::<Vec<_>>()
    {
        if let Ok(code) = std::fs::read_to_string(path) {
            script_engine
                .load_init_script(&code)
                .map_err(|e| GameError::CustomError(e.to_string()))?;
        }
    }

    for (i, def) in registry.blocks.iter().enumerate() {
        if let Some(script_path) = &def.script {
            if let Ok(code) = std::fs::read_to_string(script_path) {
                script_engine
                    .load_script(i as u32, &code)
                    .map_err(|e| GameError::CustomError(e.to_string()))?;
            } else {
                eprintln!("Script '{script_path}' not found");
            }
        }
    }

    Ok(())
}

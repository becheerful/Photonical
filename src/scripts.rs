use std::collections::HashMap;

use ggez::{GameError, GameResult};
use hecs::Entity;
use mlua::{AnyUserData, Lua, RegistryKey};

use crate::{
    defs::registry,
    ecs::{BlockType, Ecs, NetNode, Position},
    ui::UiConstructor,
    world::World,
};

const DISPATCH_FN: &str = "__dispatch";
const EVENTS_PATH: &str = "./scripts/events.lua";

mod param {
    // field names for scripts
    pub const STRING_ID: &str = "str_id";
    pub const BLOCK_INDEX_IN_REGISTRY: &str = "raw_id";
    pub const ENTITY_ID: &str = "entity_id";
    pub const ENTITY: &str = "entity";
    pub const NETWORK_ID: &str = "net_id";
    pub const POSITION: &str = "pos";
}

pub const ON_INIT: &str = "on_init";
pub mod events {
    pub const INIT: &str = "init";
    pub const SPAWN: &str = "spawn";
    pub const DESTROY: &str = "destroy";
    pub const UPDATE: &str = "update";
    pub const MOUSE_BUTTON_DOWN: &str = "mouse_button_down";
    pub const MOUSE_BUTTON_UP: &str = "mouse_button_up";
}

pub struct ScriptEngine {
    lua: mlua::Lua,
    initializers: HashMap<u32, RegistryKey>,
    module_initializers: Vec<RegistryKey>,
    event_dispatcher: RegistryKey,
}

impl ScriptEngine {
    pub fn new() -> GameResult<Self> {
        let lua = mlua::Lua::new();
        let event_dispatcher = Self::load_event_dispatcher(&lua)?;
        Ok(Self {
            lua,
            initializers: HashMap::new(),
            module_initializers: Vec::new(),
            event_dispatcher,
        }
        .init_api()
        .map_err(|_| GameError::CustomError("Unable to initialize Lua API".to_owned()))?)
    }

    pub fn json_to_lua(&self, v: &serde_json::Value) -> mlua::Result<mlua::Value> {
        match v {
            serde_json::Value::Null => Ok(mlua::Value::Nil),
            serde_json::Value::Bool(b) => Ok(mlua::Value::Boolean(*b)),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    return Ok(mlua::Value::Integer(i));
                } else {
                    return Ok(mlua::Value::Number(n.as_f64().ok_or(
                        mlua::Error::RuntimeError(format!("Invalid number {v}")),
                    )?));
                }
            }
            serde_json::Value::String(s) => Ok(mlua::Value::String(self.lua.create_string(s)?)),
            serde_json::Value::Array(v) => {
                let table = self.lua.create_table()?;
                for (i, item) in v.iter().enumerate() {
                    table.set(i + 1, self.json_to_lua(item)?)?;
                }

                Ok(mlua::Value::Table(table))
            }
            serde_json::Value::Object(m) => {
                let table = self.lua.create_table()?;
                for (k, v) in m {
                    table.set(k.to_owned(), self.json_to_lua(v)?)?;
                }

                Ok(mlua::Value::Table(table))
            }
        }
    }

    fn load_event_dispatcher(lua: &Lua) -> GameResult<RegistryKey> {
        if let Ok(code) = std::fs::read_to_string(EVENTS_PATH) {
            lua.load(code)
                .exec()
                .map_err(|e| GameError::CustomError(e.to_string()))?;

            let dispatch = lua
                .globals()
                .get::<mlua::Function>(DISPATCH_FN)
                .map_err(|_| GameError::CustomError("Unable to get event dispatcher".to_owned()))?;

            return Ok(lua.create_registry_value(dispatch).map_err(|_| {
                GameError::CustomError("Unable to initialize event dispatcher".to_owned())
            })?);
        }

        Err(GameError::FilesystemError(format!(
            "File `{EVENTS_PATH}` not found"
        )))
    }

    fn init_api(self) -> mlua::Result<Self> {
        let api = self.lua.create_table()?;
        let ui = self.lua.create_table()?;

        api.set(
            "get_name",
            self.lua.create_function(move |_, raw_id: u32| {
                Ok(registry()
                    .get_block_directly(raw_id)
                    .or(Err(mlua::Error::RuntimeError(
                        "The block with this raw ID was not found".to_owned(),
                    )))?
                    .name
                    .clone())
            })?,
        )?;

        api.set(
            "get_str_id",
            self.lua.create_function(move |_, raw_id: u32| {
                Ok(registry()
                    .get_block_directly(raw_id)
                    .or(Err(mlua::Error::RuntimeError(
                        "The block with this raw ID was not found".to_owned(),
                    )))?
                    .id
                    .clone())
            })?,
        )?;

        api.set(
            "get_size",
            self.lua.create_function(move |_, raw_id: u32| {
                Ok(registry()
                    .get_block_directly(raw_id)
                    .or(Err(mlua::Error::RuntimeError(
                        "The block with this raw ID was not found".to_owned(),
                    )))?
                    .size
                    .clone())
            })?,
        )?;

        api.set(
            "get_any_uid_at",
            self.lua
                .create_function(move |_, (world, x, y): (AnyUserData, u16, u16)| {
                    world.borrow_scoped(|world: &World| world.get_any(x, y).to_bits().get())
                })?,
        )?;

        api.set(
            "get_tile_uid_at",
            self.lua
                .create_function(move |_, (world, x, y): (AnyUserData, u16, u16)| {
                    world.borrow_scoped(|world: &World| world.map.get(x, y).to_bits().get())
                })?,
        )?;

        api.set(
            "get_block_uid_at",
            self.lua
                .create_function(move |_, (world, x, y): (AnyUserData, u16, u16)| {
                    world.borrow_scoped(|world: &World| {
                        if let Some(e) = world.get(x, y) {
                            return e.to_bits().get();
                        }

                        0
                    })
                })?,
        )?;

        api.set(
            "get_raw_id",
            self.lua
                .create_function(move |_, (ecs, entity): (AnyUserData, u64)| {
                    ecs.borrow_scoped(|ecs: &Ecs| {
                        ecs.get::<&BlockType>(Entity::from_bits(entity).unwrap())
                            .unwrap()
                            .0
                    })
                })?,
        )?;

        api.set(
            "get_imbalance",
            self.lua
                .create_function(move |_, (world, net_id): (AnyUserData, u32)| {
                    world.borrow_scoped(|world: &World| {
                        let net = world.networks.get(&net_id);
                        match net {
                            Some(n) => mlua::Value::Number(n.get_storage_imbalance() as f64),
                            None => mlua::Value::Nil,
                        }
                    })
                })?,
        )?;

        api.set(
            "get_world_width",
            self.lua.create_function(move |_, world: AnyUserData| {
                world.borrow_scoped(|world: &World| world.map.width)
            })?,
        )?;

        api.set(
            "get_world_height",
            self.lua.create_function(move |_, world: AnyUserData| {
                world.borrow_scoped(|world: &World| world.map.height)
            })?,
        )?;

        ui.set(
            "text",
            self.lua
                .create_function(move |_, (ui, text): (AnyUserData, String)| {
                    ui.borrow_mut_scoped(|ui: &mut UiConstructor| {
                        ui.text(text);
                    })
                })?,
        )?;

        ui.set(
            "clear",
            self.lua.create_function(move |_, ui: AnyUserData| {
                ui.borrow_mut_scoped(|ui: &mut UiConstructor| {
                    ui.clear();
                })
            })?,
        )?;

        self.lua.globals().set("api", api)?;
        self.lua.globals().set("ui", ui)?;

        Ok(self)
    }

    pub fn load_script(&mut self, block_id: u32, code: &str) -> mlua::Result<()> {
        let env = self.create_env_for_code(code)?;
        self.lua.load(code).exec()?;
        let init = env.get::<mlua::Function>(events::INIT)?;
        self.initializers
            .insert(block_id, self.lua.create_registry_value(init)?);
        Ok(())
    }

    pub fn emit(
        &self,
        event: &str,
        listener: Option<u32>,
        id: Option<u32>,
        world: &crate::world::World,
        ecs: &Ecs,
        ui: &mut crate::ui::UiConstructor,
        args: impl mlua::IntoLuaMulti,
    ) -> mlua::Result<()> {
        let dispatch = self
            .lua
            .registry_value::<mlua::Function>(&self.event_dispatcher)?;
        self.lua.scope(|scope| {
            let world_ud = scope.create_any_userdata_ref(world)?;
            let ecs_ud = scope.create_any_userdata_ref(ecs)?;
            let ui_ud = scope.create_any_userdata_ref_mut(ui)?;
            dispatch.call::<()>((event, listener, id, world_ud, ecs_ud, ui_ud, args))
        })
    }

    pub fn spawn_block(&mut self, entity: Entity, ecs: &mut Ecs) -> mlua::Result<()> {
        if let Ok((btype, pos, node)) =
            ecs.query_one_mut::<(&BlockType, &Position, Option<&NetNode>)>(entity)
        {
            self.lua
                .registry_value::<mlua::Function>(&self.initializers[&btype.0])?
                .call::<()>((self.create_table(&entity, btype, pos, node)?, entity.id()))?;
        }

        Ok(())
    }

    pub fn load_init_script(&mut self, code: &str) -> mlua::Result<()> {
        let env = self.create_env_for_code(code)?;
        if let Ok(v) = env.get::<mlua::Value>(ON_INIT) {
            if let Some(f) = v.as_function() {
                self.module_initializers
                    .push(self.lua.create_registry_value(f)?);
            }
        }

        Ok(())
    }

    pub fn run_init_functions(
        &mut self,
        ecs: &mut Ecs,
        ui: &mut UiConstructor,
    ) -> mlua::Result<()> {
        for key in &self.module_initializers {
            let func = self.lua.registry_value::<mlua::Function>(key)?;
            self.lua.scope(|scope| {
                let ecs_ud = scope.create_any_userdata_ref(ecs)?;
                let ui_ud = scope.create_any_userdata_ref_mut(ui)?;
                func.call::<()>((ecs_ud, ui_ud))
            })?;
        }

        Ok(())
    }

    fn create_env_for_code(&self, code: &str) -> mlua::Result<mlua::Table> {
        let mtable = self.lua.create_table()?;
        mtable.set("__index", &self.lua.globals())?;

        let env = self.lua.create_table()?;
        env.set_metatable(Some(mtable));

        self.lua.load(code).set_environment(env.clone()).exec()?;
        Ok(env)
    }

    fn create_table(
        &self,
        entity: &Entity,
        id: &BlockType,
        pos: &Position,
        node: Option<&NetNode>,
    ) -> mlua::Result<mlua::Table> {
        let block_table = self.lua.create_table()?;

        block_table.set(param::ENTITY_ID, entity.id())?;
        block_table.set(param::ENTITY, entity.to_bits().get())?;
        block_table.set(
            param::STRING_ID,
            registry().get_block_directly(id.0).unwrap().id.clone(),
        )?;
        block_table.set(param::BLOCK_INDEX_IN_REGISTRY, id.0)?;
        block_table.set(param::POSITION, vec![pos.0, pos.1])?;

        if let Some(n) = node {
            block_table.set(param::NETWORK_ID, n.0)?;
        }

        for (key, value) in &registry()
            .get_block_directly(id.0)
            .or(Err(mlua::Error::RuntimeError(
                "The block with this raw ID was not found".to_owned(),
            )))?
            .fields
        {
            block_table.set(key.to_owned(), self.json_to_lua(value)?)?;
        }

        Ok(block_table)
    }
}

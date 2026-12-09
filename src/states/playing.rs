use ggez::{
    Context, GameResult,
    event::MouseButton,
    graphics::{Color, DrawParam, Drawable, InstanceArray},
    input::keyboard::KeyCode,
};
use hecs::Entity;

use crate::{
    defs::registry,
    ecs::{
        BlockType, Ecs, LightProperties, NetNode, Position, PowerConsumer, PowerProducer,
        PowerStorage, UV,
    },
    game::SharedData,
    json::get_wavelength,
    network::{LightColor, get_color_from},
    player::Player,
    res::TEXTURE_SIZE,
    scripts::events,
    world::World,
};

pub struct PlayingState {
    cur_block: Option<u32>,
    static_layer: InstanceArray,
    dynamic_layer: InstanceArray,
    player: Player,
    world: World,
    left_button_pressed: bool,
}

impl PlayingState {
    pub fn new(ctx: &Context, data: &mut SharedData) -> GameResult<Self> {
        let world = World::new(&mut data.ecs, 128, 128)?;
        Ok(Self {
            cur_block: None,
            dynamic_layer: InstanceArray::new(ctx, data.atlas.image.clone()),
            static_layer: PlayingState::make_static_layer(ctx, &mut data.ecs, &data.atlas.image)?,
            player: Player::new(&world, &data.atlas, &data.settings),
            world,
            left_button_pressed: false,
        })
    }

    /// Iterates through the `World`'s static tiles and collects them in an `InstanceArray`. \
    /// An expensive operation that causes a noticeable drop in FPS.
    fn make_static_layer(
        ctx: &Context,
        ecs: &mut Ecs,
        image: &ggez::graphics::Image,
    ) -> GameResult<InstanceArray> {
        let mut static_layer = InstanceArray::new(ctx, image.clone());
        for (_, (id, pos)) in ecs.query_mut::<(&BlockType, &Position)>() {
            static_layer.push(
                DrawParam::new()
                    .src(registry().get_block_directly(id.0)?.uv.unwrap())
                    .dest(pos.to_vec2() * TEXTURE_SIZE),
            );
        }

        Ok(static_layer)
    }

    fn update_static_layer(
        &mut self,
        index: u32,
        raw_id: u32,
        pos: ggez::glam::UVec2,
    ) -> GameResult {
        self.static_layer.update(
            index,
            DrawParam::new()
                .src(registry().get_block_directly(raw_id)?.uv.unwrap())
                .dest(pos.as_vec2() * TEXTURE_SIZE),
        );

        Ok(())
    }

    fn add_to_dynamic_layer(&mut self, uv: &UV, pos: &Position) {
        self.dynamic_layer.push(
            DrawParam::new()
                .src(uv.0)
                .dest(pos.to_vec2() * TEXTURE_SIZE),
        );
    }

    fn remove_from_dynamic_layer(&mut self, data: &mut SharedData) {
        self.dynamic_layer.clear();
        // TODO: somehow rewrite it so we don't have to create the layer anew every time.
        for (_, (uv, pos)) in data.ecs.query_mut::<(&UV, &Position)>() {
            self.dynamic_layer.push(
                DrawParam::new()
                    .src(uv.0)
                    .dest(pos.to_vec2() * TEXTURE_SIZE),
            );
        }
    }

    fn point_to_block_pos(&self, px: f32, py: f32) -> (u16, u16) {
        (
            ((px + self.player.camera.pos.x) / TEXTURE_SIZE / self.player.camera.zoom) as u16,
            ((py + self.player.camera.pos.y) / TEXTURE_SIZE / self.player.camera.zoom) as u16,
        )
    }

    fn place_block(
        &mut self,
        ctx: &Context,
        ecs: &mut Ecs,
        uv: &UV,
        pos: &Position,
        size: u16,
        e: Entity,
    ) -> GameResult {
        self.world.place_block(pos.0, pos.1, size, e);
        crate::network::rebuild_networks(ctx, &mut self.world, ecs)?;
        self.add_to_dynamic_layer(uv, pos);
        Ok(())
    }

    fn place_tile(
        &mut self,
        index: usize,
        raw_id: u32,
        ecs: &mut Ecs,
    ) -> GameResult<Option<Entity>> {
        if let Some(entity) = self.world.map.replace_tile(index, ecs, raw_id) {
            let Ok(pos) = ecs.get::<&Position>(entity) else {
                return Ok(None);
            };

            self.update_static_layer(index as u32, raw_id, pos.to_uvec2())?;
            return Ok(Some(entity));
        }

        Ok(None)
    }

    fn remove_block(&mut self, data: &mut SharedData, ctx: &Context, x: u16, y: u16) -> GameResult {
        let mut x = x;
        let mut y = y;

        if let Some(entity) = self.world.get(x, y) {
            let mut block_type = 0;

            if let Ok((id, pos)) = data.ecs.query_one_mut::<(&BlockType, &Position)>(entity) {
                block_type = id.0;
                /*
                 * Finds the top-left corner of the block in order
                 * to correctly delete it from all the tiles it occupies.
                 */
                x = pos.0;
                y = pos.1;
            }

            if let Err(e) = data.script_engine.emit(
                events::DESTROY,
                Some(block_type),
                Some(entity.id()),
                &mut self.world,
                &mut data.ecs,
                &mut data.ui,
                (ctx.time.delta().as_secs_f32(),),
            ) {
                eprintln!("{e}");
            }

            if let Err(e) = data.ecs.despawn(entity) {
                eprintln!("{e}");
            }

            let size = registry().get_block_directly(block_type)?.size;
            for col in x..(x + size) {
                for row in y..(y + size) {
                    *self.world.get_mut(col, row) = None;
                }
            }
        }

        crate::network::rebuild_networks(ctx, &mut self.world, &mut data.ecs)?;
        self.remove_from_dynamic_layer(data);

        Ok(())
    }

    fn add_scripted_block(
        &mut self,
        data: &mut SharedData,
        ctx: &Context,
        raw_id: u32,
        x: u16,
        y: u16,
        size: u16,
        is_static_tile: bool,
    ) -> GameResult {
        let index = self.world.map.index(x, y);
        let entity;

        match self.world.block_entities[index] {
            Some(e) => {
                entity = Some(e);
            }

            None => {
                if is_static_tile {
                    entity = self.place_tile(index, raw_id, &mut data.ecs)?;
                } else {
                    let uv = data
                        .atlas
                        .make_texture_rect(&registry().get_block_directly(raw_id)?.texture)?;
                    let pos = Position(x, y);
                    let e = data.ecs.spawn((uv.clone(), BlockType(raw_id), pos.clone()));
                    self.place_block(ctx, &mut data.ecs, &uv, &pos, size, e)?;
                    entity = Some(e);
                }
            }
        }

        let Some(entity) = entity else {
            return Ok(());
        };

        if let Err(e) = data.script_engine.spawn_block(entity, &mut data.ecs) {
            eprintln!("{e}");
        }

        if let Err(e) = data.script_engine.emit(
            events::SPAWN,
            Some(raw_id),
            Some(entity.id()),
            &self.world,
            &data.ecs,
            &mut data.ui,
            (ctx.time.delta().as_secs_f32(),),
        ) {
            eprintln!("{e}");
        }

        Ok(())
    }

    fn add_energy_block<T: crate::ecs::EnergyComponent + hecs::Component>(
        &mut self,
        data: &mut SharedData,
        ctx: &Context,
        x: u16,
        y: u16,
        bd: &crate::defs::BlockDef,
        light_color: LightColor,
        component: Option<T>,
    ) -> GameResult<bool> {
        if !self.world.check_for_space(x, y, bd.size) {
            return Ok(false);
        }

        let Some(cur_block) = self.cur_block else {
            return Ok(false);
        };

        let uv = data
            .atlas
            .make_texture_rect(&registry().get_block_directly(cur_block)?.texture)?;
        let pos = Position(x, y);

        let e = match component {
            Some(c) => data.ecs.spawn((
                uv,
                BlockType(cur_block),
                pos,
                c,
                LightProperties(light_color),
                NetNode(crate::network::PLUG),
            )),

            None => data.ecs.spawn((
                uv,
                BlockType(cur_block),
                pos,
                LightProperties(light_color),
                NetNode(crate::network::PLUG),
            )),
        };

        self.place_block(ctx, &mut data.ecs, &uv, &pos, bd.size, e)?;
        Ok(true)
    }

    fn handle_click_on_block(
        &mut self,
        data: &mut SharedData,
        ctx: &Context,
        mx: f32,
        my: f32,
    ) -> GameResult {
        let (x, y) = self.point_to_block_pos(mx, my);
        let Some(cur_block) = self.cur_block else {
            let entity = self.world.get_any(x, y);
            if let Err(e) = data.script_engine.emit(
                events::MOUSE_BUTTON_DOWN,
                Some(data.ecs.get::<&BlockType>(entity).unwrap().0),
                Some(entity.id()),
                &self.world,
                &data.ecs,
                &mut data.ui,
                (ctx.time.delta().as_secs_f32(),),
            ) {
                eprintln!("{e}");
            }

            return Ok(());
        };

        let index = self.world.map.index(x, y);

        let bd = registry().get_block_directly(cur_block)?;
        let has_network = !bd.net.is_empty();

        if has_network && let Some(net_mask) = bd.net.get(crate::json::fields::ENERGY_MASK) {
            match net_mask.as_u64().unwrap_or(0) as u8 {
                crate::network::mask::PRODUCER => {
                    let power = crate::json::get_energy_interaction_value::<PowerProducer>(bd)?;
                    if !self.add_energy_block::<PowerProducer>(
                        data,
                        ctx,
                        x,
                        y,
                        bd,
                        get_color_from(get_wavelength(bd)?),
                        Some(PowerProducer(power)),
                    )? {
                        return Ok(());
                    }
                }

                crate::network::mask::CONSUMER => {
                    let demand = crate::json::get_energy_interaction_value::<PowerConsumer>(bd)?;
                    if !self.add_energy_block::<PowerConsumer>(
                        data,
                        ctx,
                        x,
                        y,
                        bd,
                        get_color_from(get_wavelength(bd)?),
                        Some(PowerConsumer(demand)),
                    )? {
                        return Ok(());
                    }
                }

                crate::network::mask::STORAGE => {
                    if !self.add_energy_block::<PowerStorage>(
                        data,
                        ctx,
                        x,
                        y,
                        bd,
                        LightColor::Undefined,
                        Some(PowerStorage),
                    )? {
                        return Ok(());
                    }
                }

                crate::network::mask::NODE => {
                    // Technically, it's not a storage. This is a workaround. Just ignore it.
                    if !self.add_energy_block::<PowerStorage>(
                        data,
                        ctx,
                        x,
                        y,
                        bd,
                        LightColor::Undefined,
                        None,
                    )? {
                        return Ok(());
                    }
                }

                _ => {
                    return Err(ggez::GameError::ConfigError("No such mask".to_owned()));
                }
            }
        }

        if bd.script.is_some() {
            self.add_scripted_block(data, ctx, cur_block, x, y, bd.size, bd.editor_only)?;
        } else if !has_network {
            self.place_tile(index, cur_block, &mut data.ecs)?;
        }

        Ok(())
    }
}

impl super::State for PlayingState {
    fn update(&mut self, data: &mut SharedData, ctx: &mut Context) -> GameResult {
        self.player.camera.update();
        if let Err(e) = data.script_engine.emit(
            events::UPDATE,
            None,
            None,
            &self.world,
            &data.ecs,
            &mut data.ui,
            (ctx.time.delta().as_secs_f32(),),
        ) {
            eprintln!("{e}");
        }

        Ok(())
    }

    fn draw(
        &mut self,
        data: &mut SharedData,
        ctx: &mut Context,
        canvas: &mut ggez::graphics::Canvas,
    ) -> GameResult {
        let draw_param = DrawParam::default()
            .dest(-self.player.camera.pos)
            .scale(ggez::glam::Vec2::splat(self.player.camera.zoom));

        self.static_layer.draw(canvas, draw_param);
        self.dynamic_layer.draw(canvas, draw_param);

        for beam in &self.world.connections {
            canvas.draw(beam, draw_param);
        }

        if data.settings.show_fps {
            canvas.draw(
                ggez::graphics::Text::new(format!("FPS: {:.0}", ctx.time.fps()))
                    .set_font("ScienceGothic")
                    .set_scale(36.0),
                DrawParam::new().color(Color::BLACK),
            );
        }

        self.player.draw(ctx, canvas, &data.atlas)?;
        Ok(())
    }

    fn window_resize(
        &mut self,
        data: &mut SharedData,
        _ctx: &mut Context,
        new_width: f32,
        new_height: f32,
    ) -> GameResult {
        data.settings.screen_width = new_width;
        data.settings.screen_height = new_height;
        self.player
            .resize_event(&self.world.map, new_width, new_height);
        Ok(())
    }

    fn key_down_event(
        &mut self,
        data: &mut SharedData,
        _ctx: &mut Context,
        input: ggez::input::keyboard::KeyInput,
        _repeated: bool,
    ) -> GameResult {
        if let Some(key) = input.keycode {
            match key {
                KeyCode::F1 => {
                    data.settings.show_fps = !data.settings.show_fps;
                }

                KeyCode::F2 => {
                    data.settings.editor_mode = !data.settings.editor_mode;
                    self.player.ui.block_list.update_block_list(&data.settings);
                }

                _ => {
                    if let Some(key) = input.keycode {
                        self.player.camera.key_down_event(key);
                    }
                }
            }
        }

        Ok(())
    }

    fn key_up_event(
        &mut self,
        _data: &mut SharedData,
        _ctx: &mut Context,
        input: ggez::input::keyboard::KeyInput,
    ) -> GameResult {
        if let Some(key) = input.keycode {
            self.player.camera.key_up_event(key);
        }

        Ok(())
    }

    fn mouse_motion_event(
        &mut self,
        data: &mut SharedData,
        _ctx: &mut Context,
        x: f32,
        y: f32,
        _dx: f32,
        dy: f32,
    ) -> GameResult {
        if self.left_button_pressed {
            self.player.ui.block_list.mouse_motion_event(
                data.settings.ui_mouse_wheel_sensitivity,
                x,
                y,
                dy,
            );
        }

        Ok(())
    }

    fn mouse_button_down_event(
        &mut self,
        data: &mut SharedData,
        ctx: &mut Context,
        button: MouseButton,
        mx: f32,
        my: f32,
    ) -> GameResult {
        match button {
            MouseButton::Left => {
                self.left_button_pressed = true;

                let index = self
                    .player
                    .ui
                    .block_list
                    .mouse_button_down_event(&data.settings, ggez::glam::Vec2::new(mx, my));

                if index != None {
                    self.cur_block = index;
                    return Ok(());
                }

                self.handle_click_on_block(data, ctx, mx, my)?;
            }

            MouseButton::Middle => {
                let (x, y) = self.point_to_block_pos(mx, my);
                let Some(entity) = self.world.get(x, y) else {
                    return Ok(());
                };

                if let Ok(id) = data.ecs.get::<&BlockType>(entity) {
                    self.cur_block = Some(id.0);
                }
            }

            MouseButton::Right => {
                if self.cur_block.is_some() {
                    self.cur_block = None;
                } else {
                    let (x, y) = self.point_to_block_pos(mx, my);
                    self.remove_block(data, ctx, x, y)?;
                }
            }

            MouseButton::Other(_) => {}
        }

        Ok(())
    }

    fn mouse_button_up_event(
        &mut self,
        data: &mut SharedData,
        ctx: &mut Context,
        button: MouseButton,
        mx: f32,
        my: f32,
    ) -> GameResult {
        if button == MouseButton::Left {
            let (x, y) = self.point_to_block_pos(mx, my);
            let entity = self.world.get_any(x, y);

            if let Err(e) = data.script_engine.emit(
                events::MOUSE_BUTTON_UP,
                Some(data.ecs.get::<&BlockType>(entity).unwrap().0),
                Some(entity.id()),
                &self.world,
                &data.ecs,
                &mut data.ui,
                (ctx.time.delta().as_secs_f32(),),
            ) {
                eprintln!("{e}");
            }

            self.left_button_pressed = false;
        }

        Ok(())
    }

    fn mouse_wheel_event(
        &mut self,
        data: &mut SharedData,
        ctx: &mut Context,
        _x: f32,
        y: f32,
    ) -> GameResult {
        if !self.player.ui.block_list.scroll(
            data.settings.ui_mouse_wheel_sensitivity,
            ctx.mouse.position(),
            y,
        ) {
            self.player.camera.change_zoom(y, &data.settings);
            self.player.camera.resize_event(
                &self.world.map,
                data.settings.screen_width,
                data.settings.screen_height,
            );
        }

        Ok(())
    }
}

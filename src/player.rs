use ggez::{glam::Vec2, input::keyboard::KeyCode};

use crate::{Settings, world::GridMap};

const MIN_ZOOM: f32 = 1.0;
const MAX_ZOOM: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct Camera {
    pub pos: Vec2,
    pub zoom: f32,
    pub movement_speed: f32,
    pub screen_bounds: Vec2,
    pub directions: [bool; 4],
}

impl Camera {
    const UP: usize = 0;
    const LEFT: usize = 1;
    const DOWN: usize = 2;
    const RIGHT: usize = 3;

    pub fn new(map: &GridMap, settings: &Settings) -> Self {
        Camera {
            pos: Vec2::ZERO,
            zoom: MIN_ZOOM,
            movement_speed: 5.0,
            screen_bounds: Vec2::new(
                map.absolute_width - settings.screen_width,
                map.absolute_height - settings.screen_height,
            ),
            directions: [false; 4],
        }
    }

    pub fn update(&mut self) {
        let mut dir = Vec2::ZERO;

        if self.directions[Self::UP] {
            dir -= Vec2::Y;
        }

        if self.directions[Self::LEFT] {
            dir -= Vec2::X;
        }

        if self.directions[Self::DOWN] {
            dir += Vec2::Y;
        }

        if self.directions[Self::RIGHT] {
            dir += Vec2::X
        }

        self.pos = (self.pos + dir.normalize_or_zero() * self.movement_speed)
            .clamp(Vec2::ZERO, self.screen_bounds);
    }

    pub fn change_zoom(&mut self, factor: f32, settings: &Settings) {
        self.zoom = (self.zoom + factor * settings.aspect_mouse_wheel_sensitivity)
            .clamp(MIN_ZOOM, MAX_ZOOM);
    }

    pub fn resize_event(&mut self, map: &GridMap, new_width: f32, new_height: f32) {
        self.screen_bounds.x = map.absolute_width * self.zoom - new_width;
        self.screen_bounds.y = map.absolute_height * self.zoom - new_height;
    }

    pub fn key_down_event(&mut self, keycode: KeyCode) {
        match keycode {
            KeyCode::W => self.directions[Self::UP] = true,
            KeyCode::A => self.directions[Self::LEFT] = true,
            KeyCode::S => self.directions[Self::DOWN] = true,
            KeyCode::D => self.directions[Self::RIGHT] = true,
            _ => {}
        }
    }

    pub fn key_up_event(&mut self, keycode: KeyCode) {
        match keycode {
            KeyCode::W => self.directions[Self::UP] = false,
            KeyCode::A => self.directions[Self::LEFT] = false,
            KeyCode::S => self.directions[Self::DOWN] = false,
            KeyCode::D => self.directions[Self::RIGHT] = false,
            _ => {}
        }
    }
}

pub struct Player {
    pub camera: Camera,
    pub ui: crate::ui::PlayerUI,
}

impl Player {
    pub fn new(
        ctx: &ggez::Context,
        world: &crate::world::World,
        atlas: &crate::res::Atlas,
        settings: &Settings,
    ) -> Self {
        Self {
            camera: Camera::new(&world.map, settings),
            ui: crate::ui::PlayerUI::new(ctx, atlas, settings),
        }
    }

    pub fn update(
        &mut self,
        ctx: &mut ggez::Context,
        atlas: &crate::res::Atlas,
        cur_block: &mut Option<u32>,
    ) {
        self.camera.update();
        self.ui.update(ctx, atlas, cur_block);
    }

    pub fn draw(&mut self, canvas: &mut ggez::graphics::Canvas) {
        self.ui.draw(canvas);
    }

    pub fn resize_event(&mut self, map: &GridMap, new_width: f32, new_height: f32) {
        self.camera.resize_event(map, new_width, new_height);
    }
}

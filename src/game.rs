use ggez::{
    Context, GameResult,
    conf::FullscreenType,
    event::{EventHandler, MouseButton},
    input::keyboard::KeyInput,
};

use crate::{Settings, ecs::Ecs, res::Atlas, scripts::ScriptEngine, ui::UiConstructor};

pub struct SharedData {
    pub atlas: Atlas,
    pub script_engine: ScriptEngine,
    pub ecs: Ecs,
    pub ui: UiConstructor,
    pub settings: Settings,
}

pub struct GameHandler {
    pub state: Box<dyn crate::states::State>,
    pub data: SharedData,
}

impl GameHandler {
    pub fn new(
        ctx: &mut Context,
        atlas: Atlas,
        script_engine: ScriptEngine,
        settings: Settings,
    ) -> GameResult<Self> {
        let mut data = SharedData {
            atlas,
            script_engine,
            ecs: Ecs::new(),
            ui: UiConstructor::new(),
            settings,
        };

        if let Err(e) = data
            .script_engine
            .run_init_functions(&mut data.ecs, &mut data.ui)
        {
            eprintln!("{e}");
        }

        Ok(GameHandler {
            state: Box::new(crate::states::playing::PlayingState::new(ctx, &mut data)?),
            data,
        })
    }

    pub fn quit(&self, ctx: &mut Context) {
        if let Ok(s) = toml::to_string(&self.data.settings) {
            if let Err(e) = std::fs::write("./settings.toml", s) {
                eprintln!("{e}");
            }
        }

        ctx.request_quit();
    }
}

impl EventHandler for GameHandler {
    fn key_down_event(&mut self, ctx: &mut Context, input: KeyInput, repeated: bool) -> GameResult {
        if input.keycode == Some(ggez::input::keyboard::KeyCode::Escape) {
            self.quit(ctx);
        } else if input.keycode == Some(ggez::input::keyboard::KeyCode::F11) {
            let new_type = match self.data.settings.fullscreen_type {
                FullscreenType::Windowed => FullscreenType::Desktop,
                _ => FullscreenType::Windowed,
            };

            self.data.settings.fullscreen_type = new_type;
            ctx.gfx.set_fullscreen(new_type)?;
        }

        self.state
            .key_down_event(&mut self.data, ctx, input, repeated)?;
        Ok(())
    }

    fn key_up_event(&mut self, ctx: &mut Context, input: KeyInput) -> GameResult {
        self.state.key_up_event(&mut self.data, ctx, input)?;
        Ok(())
    }

    fn mouse_motion_event(
        &mut self,
        ctx: &mut Context,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    ) -> GameResult {
        self.state
            .mouse_motion_event(&mut self.data, ctx, x, y, dx, dy)?;
        Ok(())
    }

    fn mouse_button_down_event(
        &mut self,
        ctx: &mut Context,
        button: ggez::event::MouseButton,
        mx: f32,
        my: f32,
    ) -> GameResult {
        self.state
            .mouse_button_down_event(&mut self.data, ctx, button, mx, my)?;
        Ok(())
    }

    fn mouse_button_up_event(
        &mut self,
        ctx: &mut Context,
        button: MouseButton,
        mx: f32,
        my: f32,
    ) -> GameResult {
        self.state
            .mouse_button_up_event(&mut self.data, ctx, button, mx, my)?;
        Ok(())
    }

    fn mouse_wheel_event(&mut self, ctx: &mut Context, x: f32, y: f32) -> GameResult {
        self.state.mouse_wheel_event(&mut self.data, ctx, x, y)?;
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context) -> GameResult {
        self.state.update(&mut self.data, ctx)?;
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let mut canvas = ggez::graphics::Canvas::from_frame(ctx, ggez::graphics::Color::WHITE);
        canvas.set_sampler(ggez::graphics::Sampler::nearest_clamp());

        self.state.draw(&mut self.data, ctx, &mut canvas)?;

        for ui_component in &self.data.ui.targets {
            ui_component.draw(&mut canvas, ggez::graphics::DrawParam::default());
        }

        canvas.finish(ctx)?;
        Ok(())
    }

    fn resize_event(&mut self, ctx: &mut Context, width: f32, height: f32) -> GameResult {
        self.data.settings.screen_width = width;
        self.data.settings.screen_height = height;
        self.state
            .window_resize(&mut self.data, ctx, width, height)?;
        Ok(())
    }
}

use crate::{Settings, res::Atlas};
use block_list::BlockListUI;
use ggez::graphics::{Canvas, DrawParam};

pub mod block_list;

pub trait UiComponent {
    fn draw(&self, canvas: &mut Canvas, param: DrawParam);
}

impl<T: ggez::graphics::Drawable> UiComponent for T {
    fn draw(&self, canvas: &mut Canvas, param: DrawParam) {
        self.draw(canvas, param);
    }
}

pub struct UiConstructor {
    pub targets: Vec<Box<dyn UiComponent>>,
}

impl UiConstructor {
    pub fn new() -> Self {
        Self {
            targets: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.targets.clear();
    }

    pub fn text(&mut self, text: impl Into<String>) {
        self.targets.push(Box::new(
            ggez::graphics::Text::new(text)
                .set_font("ScienceGothic")
                .set_scale(36.0)
                .to_owned(),
        ));
    }
}

pub trait UI {
    fn get_texture_path() -> &'static str;
    fn resize_event(&mut self, new_width: f32, new_height: f32);
}

pub struct PlayerUI {
    pub block_list: BlockListUI,
}

impl PlayerUI {
    pub fn new(atlas: &Atlas, settings: &Settings) -> Self {
        Self {
            block_list: BlockListUI::new(atlas, settings),
        }
    }

    pub fn collect_ui_paths() -> Vec<String> {
        vec![BlockListUI::get_texture_path().to_owned()]
    }

    pub fn draw(
        &self,
        ctx: &ggez::Context,
        canvas: &mut ggez::graphics::Canvas,
        atlas: &Atlas,
    ) -> ggez::GameResult {
        self.block_list.draw(ctx, canvas, atlas)
    }

    pub fn resize_event(&mut self, new_width: f32, new_height: f32) {
        self.block_list.resize_event(new_width, new_height);
    }
}

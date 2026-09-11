use crate::{Settings, res::Atlas};
use block_list::BlockListUI;

pub mod block_list;

pub struct PlayerUI {
    pub block_list: BlockListUI,
}

impl PlayerUI {
    pub fn new(ctx: &ggez::Context, atlas: &Atlas, settings: &Settings) -> Self {
        Self {
            block_list: BlockListUI::new(ctx, atlas, settings),
        }
    }

    pub fn update(&mut self, ctx: &mut ggez::Context, atlas: &Atlas, cur_block: &mut Option<u32>) {
        self.block_list.update(ctx, atlas, cur_block);
    }

    pub fn draw(&mut self, canvas: &mut ggez::graphics::Canvas) {
        let draw_param = ggez::graphics::DrawParam::default();
        canvas.draw(&self.block_list.gui, draw_param);
    }
}

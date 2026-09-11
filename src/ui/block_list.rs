use crate::Settings;

pub struct BlockListUI {
    atlas: ggegui::egui::TextureHandle,
    pub gui: ggegui::Gui,
    blocks: Vec<crate::defs::BlockDef>,
}

impl BlockListUI {
    pub fn new(ctx: &ggez::Context, atlas: &crate::res::Atlas, settings: &Settings) -> Self {
        let mut gui = ggegui::Gui::new(ctx);
        Self {
            atlas: gui.ctx().load_texture(
                "atlas",
                ggegui::egui::ColorImage::from_rgba_unmultiplied(
                    [atlas.image.width() as usize, atlas.image.height() as usize],
                    &atlas.image.to_pixels(&ctx.gfx).unwrap(),
                ),
                ggegui::egui::TextureOptions::default(),
            ),
            gui,
            blocks: Self::get_block_list(settings),
        }
    }

    fn get_block_list(settings: &Settings) -> Vec<crate::defs::BlockDef> {
        crate::defs::registry()
            .get_all_blocks()
            .iter()
            .filter(|def| !def.editor_only || settings.editor_mode)
            .map(|def| def.clone())
            .collect()
    }

    pub fn update_block_list(&mut self, settings: &Settings) {
        self.blocks = Self::get_block_list(settings);
    }

    pub fn update(
        &mut self,
        ctx: &mut ggez::Context,
        atlas: &crate::res::Atlas,
        cur_block: &mut Option<u32>,
    ) {
        let gui_ctx = self.gui.ctx();
        ggegui::egui::Window::new("Blocks")
            .resizable(false)
            .show(&gui_ctx, |ui| {
                ggegui::egui::ScrollArea::vertical().show(ui, |ui| {
                    ggegui::egui::Grid::new("block_grid").show(ui, |ui| {
                        for (i, def) in self.blocks.iter().enumerate() {
                            let Ok(uv_ggez) = atlas.get_block_uv(def) else {
                                continue;
                            };

                            let uv_egui = ggegui::egui::Rect::from_min_size(
                                ggegui::egui::pos2(uv_ggez.x, uv_ggez.y),
                                ggegui::egui::vec2(uv_ggez.w, uv_ggez.h),
                            );

                            let image = ggegui::egui::Image::new(&self.atlas)
                                .uv(uv_egui)
                                .max_size(ggegui::egui::vec2(64.0, 64.0));

                            if ui
                                .add(ggegui::egui::ImageButton::new(image))
                                .on_hover_text_at_pointer(&def.name)
                                .clicked()
                            {
                                *cur_block =
                                    Some(crate::defs::registry().get_block_index(&def.id).unwrap());
                            }

                            if i != 0 && i % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
        self.gui.update(ctx);
    }
}

import fs from 'node:fs';

const path = 'crates/ui-egui/src/canvas.rs';
let source = fs.readFileSync(path, 'utf8');
const anchor = '        let view_key = view.view_key();\n';
if (!source.includes(anchor)) {
  throw new Error('view key anchor not found');
}
const diagnostic = `${anchor}        let (m20_scroll, m20_zoom, m20_modifiers) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers));
        if m20_scroll != egui::Vec2::ZERO || (m20_zoom - 1.0).abs() > f32::EPSILON {
            let m20_focus = ui.ctx().memory(|memory| memory.focused());
            log::info!(
                "m20: tab {view_key} scroll {m20_scroll:?} zoom {m20_zoom:.4} ctrl {} alt {} shift {} command {} window_focused {} focus {m20_focus:?}",
                m20_modifiers.ctrl,
                m20_modifiers.alt,
                m20_modifiers.shift,
                m20_modifiers.command,
                ui.input(|i| i.focused),
            );
        }
`;
source = source.replace(anchor, diagnostic);
fs.writeFileSync(path, source);

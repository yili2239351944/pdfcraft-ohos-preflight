import fs from 'node:fs';
import nodePath from 'node:path';

const path = process.argv[2] || 'crates/pages/src/ui/view.rs';
const manifest = nodePath.join(nodePath.dirname(path), '../../Cargo.toml');
if (fs.existsSync(manifest)) {
  let manifestText = fs.readFileSync(manifest, 'utf8');
  if (!/^\s*log\s*=/m.test(manifestText)) {
    manifestText = manifestText.replace('[dependencies]\n', '[dependencies]\nlog = "0.4"\n');
    fs.writeFileSync(manifest, manifestText);
  }
}
let src = fs.readFileSync(path, 'utf8');
if (src.includes('m22v: total')) process.exit(0);

function replaceOnce(from, to) {
  if (!src.includes(from)) throw new Error('anchor not found: ' + from.split('\n')[0]);
  src = src.replace(from, to);
}

replaceOnce(
  '        let mut spacing = PageMetrics::new().show_at(ui, Rect::from_min_size(rect.min, Vec2::ZERO)).spacing;\n',
  '        let m22v_start = std::time::Instant::now();\n        let mut spacing = PageMetrics::new().show_at(ui, Rect::from_min_size(rect.min, Vec2::ZERO)).spacing;\n',
);
replaceOnce(
  '        let mut held = Held::new(Bind::bound(state));\n',
  '        let m22v_setup_ms = m22v_start.elapsed().as_secs_f64() * 1000.0;\n        let mut m22v_body_ms = 0.0f64;\n        let mut held = Held::new(Bind::bound(state));\n',
);
replaceOnce(
  '            with_canvas_space(ui, pending.space, |ui| {\n                body(ui, &PageBody { rect: body_rect, pages: &next.pages, view: next.view, pass: pass.as_ref() }, session)\n            });\n',
  '            with_canvas_space(ui, pending.space, |ui| {\n                let m22v_b = std::time::Instant::now();\n                body(ui, &PageBody { rect: body_rect, pages: &next.pages, view: next.view, pass: pass.as_ref() }, session);\n                m22v_body_ms += m22v_b.elapsed().as_secs_f64() * 1000.0;\n            });\n',
);
replaceOnce(
  '        let mut shown =\n            if take_room { canvas.show_at_taking_room(ui, canvas_rect, &mut canvas_body) } else { canvas.show_at(ui, canvas_rect, &mut canvas_body) };\n',
  '        let m22v_show_start = std::time::Instant::now();\n        let mut shown =\n            if take_room { canvas.show_at_taking_room(ui, canvas_rect, &mut canvas_body) } else { canvas.show_at(ui, canvas_rect, &mut canvas_body) };\n        let m22v_show_ms = m22v_show_start.elapsed().as_secs_f64() * 1000.0;\n',
);
replaceOnce(
  '    let slot = PaintSlot::reserve(&ui.painter_at(cx.rect));\n    let pass = tool_pass(&cx.env);\n',
  '    let slot = PaintSlot::reserve(&ui.painter_at(cx.rect));\n    let mut m22v_before_ms = 0.0f64;\n    let mut m22v_pictures_ms = 0.0f64;\n    let mut m22v_stores_ms = 0.0f64;\n    let mut m22v_paste_ms = 0.0f64;\n    let mut m22v_bars_ms = 0.0f64;\n    let pass = tool_pass(&cx.env);\n',
);
replaceOnce(
  '        let (thumbs, details) = page_stores(&ctx, cx.id, picture_options(&ctx));\n',
  '        let m22v_stores_start = std::time::Instant::now();\n        let (thumbs, details) = page_stores(&ctx, cx.id, picture_options(&ctx));\n',
);
replaceOnce(
  '        let frames: Vec<PageFrame> =\n',
  '        m22v_stores_ms = m22v_stores_start.elapsed().as_secs_f64() * 1000.0;\n        let frames: Vec<PageFrame> =\n',
);
replaceOnce(
  '        let pasteboard = Pasteboard::new(words.pasteboard.clone(), &frames).border(border).show_at(ui, cx.rect);\n',
  '        let m22v_paste_start = std::time::Instant::now();\n        let pasteboard = Pasteboard::new(words.pasteboard.clone(), &frames).border(border).show_at(ui, cx.rect);\n        m22v_paste_ms = m22v_paste_start.elapsed().as_secs_f64() * 1000.0;\n',
);
replaceOnce(
  '            bars.show_at(ui, cx.rect).view.value().cloned()\n',
  '            {\n                let m22v_bars_start = std::time::Instant::now();\n                let moved = bars.show_at(ui, cx.rect).view.value().cloned();\n                m22v_bars_ms = m22v_bars_start.elapsed().as_secs_f64() * 1000.0;\n                moved\n            }\n',
);
replaceOnce(
  '    let tool_view = before(ui, &PageBody { rect: inputs.body_rect(cx.rect), pages: &preliminary, view: shown, pass: pass.as_ref() })\n',
  '    let m22v_before_start = std::time::Instant::now();\n    let tool_view = before(ui, &PageBody { rect: inputs.body_rect(cx.rect), pages: &preliminary, view: shown, pass: pass.as_ref() })\n',
);
replaceOnce(
  '    let pre_shapes = slot.take_after(ui.ctx());\n',
  '    m22v_before_ms = m22v_before_start.elapsed().as_secs_f64() * 1000.0;\n    let pre_shapes = slot.take_after(ui.ctx());\n',
);
replaceOnce(
  '        let pictures =\n            PagePictures::new(source, &pages, cx.id, paper).label(words.text.clone()).hold_detail(pointer_zoom || travel != 0.0 || bar_drag);\n',
  '        let m22v_pictures_start = std::time::Instant::now();\n        let pictures =\n            PagePictures::new(source, &pages, cx.id, paper).label(words.text.clone()).hold_detail(pointer_zoom || travel != 0.0 || bar_drag);\n',
);
replaceOnce(
  '        // Pages scrolled out of reach give their pictures back (WordCraft #811: a long scroll held every page it had\n',
  '        m22v_pictures_ms = m22v_pictures_start.elapsed().as_secs_f64() * 1000.0;\n        // Pages scrolled out of reach give their pictures back (WordCraft #811: a long scroll held every page it had\n',
);
replaceOnce(
  '        Some((seen, pending))\n    })\n}\n\n/// What a pass decides after the app\'s body ran in it',
  '        log::info!("m22v: pass {:.1} ms, before {:.1}, stores {:.1}, paste {:.1}, bars {:.1}, pictures {:.1}", m22v_before_start.elapsed().as_secs_f64() * 1000.0, m22v_before_ms, m22v_stores_ms, m22v_paste_ms, m22v_bars_ms, m22v_pictures_ms);\n        Some((seen, pending))\n    })\n}\n\n/// What a pass decides after the app\'s body ran in it',
);
replaceOnce(
  '        let output = shown.output;\n',
  '        log::info!("m22v: total {:.1} ms, setup {:.1}, body {:.1}, show {:.1}", m22v_start.elapsed().as_secs_f64() * 1000.0, m22v_setup_ms, m22v_body_ms, m22v_show_ms);\n        let output = shown.output;\n',
);
fs.writeFileSync(path, src);

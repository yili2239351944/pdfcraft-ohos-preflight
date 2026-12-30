import fs from 'node:fs';

const path = process.argv[2] || 'crates/ui-egui/src/canvas.rs';
let source = fs.readFileSync(path, 'utf8');
const startAnchor = '    let source = DocPages::new(&app.session, doc_id).rotated(state.rotation).revisions(revisions).reports(reports);\n';
const endAnchor = '                .show_at_with(ui, rect, &mut callbacks, page_before, page_body)\n        })\n        .inner;\n';
if (!source.includes(startAnchor) || !source.includes(endAnchor)) {
  throw new Error('perf probe anchors not found');
}
source = source.replace(startAnchor, '    let m22_started = std::time::Instant::now();\n' + startAnchor);
source = source.replace(
  endAnchor,
  endAnchor + '    log::info!("m22: page_view {:.1} ms, visible {} pages, ui {:.1} ms", m22_started.elapsed().as_secs_f64() * 1000.0, out.visible.len(), ui.input(|i| i.time));\n',
);
fs.writeFileSync(path, source);

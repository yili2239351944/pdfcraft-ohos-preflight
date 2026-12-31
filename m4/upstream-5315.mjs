import fs from 'node:fs';
import nodePath from 'node:path';

const root = process.argv[2];
if (!root) throw new Error('repo root required');
const file = (p) => nodePath.join(root, p);
const viewPath = file('crates/pages/src/ui/view.rs');
const picturesPath = file('crates/pages/src/ui/view/pictures.rs');
const thumbsPath = file('crates/ui-contract/src/primitives/textures/thumbnails.rs');

function edit(path, edits) {
  let src = fs.readFileSync(path, 'utf8');
  const marker = 'm33: upstream 5315';
  if (src.includes(marker)) return;
  for (const [from, to] of edits) {
    if (!src.includes(from)) throw new Error(`${nodePath.basename(path)} anchor missing: ${from.split('\n')[0]}`);
    src = src.replace(from, to);
  }
  fs.writeFileSync(path, src);
}

edit(thumbsPath, [
  [
    '    /// The longest side of the picture, in pixels: a multiple of 16.\n',
    '    /// The longest side of the picture, in pixels: a multiple of 16, or the exact side for a texel-aligned page. // m33: upstream 5315\n',
  ],
  [
    '    /// The request for the part `region` of the frame (fractions of the frame, 0 to 1).\n',
    '    pub fn exact(points: f32, pixels_per_point: f32) -> ThumbRequest {\n        let pixels = points * pixels_per_point;\n        let side = if pixels.is_finite() { pixels.round().clamp(1.0, MAX_TEXTURE as f32) as u32 } else { 1 };\n        ThumbRequest { side, pixels_per_point, region: None }\n    }\n\n    /// The request for the part `region` of the frame (fractions of the frame, 0 to 1).\n',
  ],
]);

edit(picturesPath, [
  [
    '    Priority, StateLook, TextureState, TextureStoreOptions, ThumbPaint, ThumbRequest, ThumbnailOptions, Thumbnails, texture_side,\n',
    '    Priority, StateLook, TextureState, TextureStoreOptions, ThumbFit, ThumbPaint, ThumbRequest, ThumbnailOptions, Thumbnails, texture_side,\n',
  ],
  [
    'use egui::{Context, Id, Rect, Response, Vec2, pos2};\n',
    'use egui::{Context, Id, Rect, Response, Vec2, pos2, vec2};\n',
  ],
  [
    '    #[prop]\n    hold_detail: bool,\n',
    '    #[prop]\n    hold_detail: bool,\n    /// Pages meet with no gap between them: a picture must reach its placed far edge so no paper strip shows at the seam.\n    #[prop]\n    gapless: bool,\n',
  ],
  [
    '        PagePictures { common: Common::new(), source, pages, owner, paper, hold_detail: false, describer: None }\n',
    '        PagePictures { common: Common::new(), source, pages, owner, paper, hold_detail: false, gapless: false, describer: None }\n',
  ],
  [
    '            thumbs.paint(&painter, placed.rect, &placed.picture, &paint);\n',
    '            let (target, fit) = texel_aligned(placed.rect, &placed.picture, ppp, self.gapless); // m33: upstream 5315\n            thumbs.paint(&painter, target, &placed.picture, &paint.fit(fit));\n',
  ],
  [
    '                    details.paint(&painter, detail.rect, &state, &paint);\n',
    '                    let (target, fit) = texel_aligned(detail.rect, &state, ppp, false);\n                    details.paint(&painter, target, &state, &paint.fit(fit));\n',
  ],
  [
    '/// The picture of the part of a page in view, for a page larger than the texture side.\n',
    'const TEXEL_SLACK: f32 = 2.0;\n\nfn texel_aligned(rect: Rect, picture: &TextureState, ppp: f32, cover_edges: bool) -> (Rect, ThumbFit) {\n    let TextureState::Ready(texture) = picture else { return (rect, ThumbFit::Contain) };\n    let texels = texture.size_vec2();\n    if !ppp.is_finite() || ppp <= 0.0 || (texels - rect.size() * ppp).abs().max_elem() >= TEXEL_SLACK {\n        return (rect, ThumbFit::Contain);\n    }\n    let min_px = vec2((rect.min.x * ppp).round(), (rect.min.y * ppp).round());\n    if cover_edges {\n        let max_px = vec2((rect.max.x * ppp).round(), (rect.max.y * ppp).round());\n        if min_px.x + texels.x < max_px.x || min_px.y + texels.y < max_px.y {\n            return (rect, ThumbFit::Cover);\n        }\n    }\n    (Rect::from_min_max(pos2(min_px.x / ppp, min_px.y / ppp), pos2((min_px.x + texels.x) / ppp, (min_px.y + texels.y) / ppp)), ThumbFit::Contain)\n}\n\n/// The picture of the part of a page in view, for a page larger than the texture side.\n',
  ],
  [
    '        let request = ThumbRequest::for_cell(longest as f32 / ppp, ppp).region(part);\n',
    '        let request = ThumbRequest::exact(longest as f32 / ppp, ppp).region(part);\n',
  ],
]);

edit(viewPath, [
  [
    '        let ask = |page: usize, side: f32, priority: Priority| thumbs.state(&ctx, source, &page, &ThumbRequest::for_cell(side, ppp), priority);\n',
    '        let ask = |page: usize, side: f32, priority: Priority| thumbs.state(&ctx, source, &page, &ThumbRequest::exact(side, ppp), priority); // m33: upstream 5315\n',
  ],
  [
    '                let picture = ask(page, rect.width().max(rect.height()), Priority::VISIBLE);\n',
    '                let unsnapped = drawn_frame.screen_rect(&drawn.layout.rects[page], &shown, None, state.page_gaps).size();\n                let picture = ask(page, unsnapped.x.max(unsnapped.y), Priority::VISIBLE);\n',
  ],
  [
    '        let pictures =\n            PagePictures::new(source, &pages, cx.id, paper).label(words.text.clone()).hold_detail(pointer_zoom || travel != 0.0 || bar_drag);\n',
    '        let pictures = PagePictures::new(source, &pages, cx.id, paper)\n            .label(words.text.clone())\n            .hold_detail(pointer_zoom || travel != 0.0 || bar_drag)\n            .gapless(!state.page_gaps);\n',
  ],
]);

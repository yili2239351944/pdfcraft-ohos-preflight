
// OpenHarmony: the system's faces live in /system/fonts, which the default candidates' font
// directories never list — the installed-font scan finds nothing there and every script the
// app's own faces lack (Han, Kana, Thai, ...) draws as tofu. The app re-installs these fonts
// on the first frame and on every language change, so the candidates belong in this
// constructor rather than in a one-time bootstrap override.

/// The on-demand system font candidates of this build: OpenHarmony's `/system/fonts`.
fn ohos_candidates() -> std::sync::Arc<dyn craft::ui::fonts::FontCandidates> {
    std::sync::Arc::new(ohos_candidates_impl::OhosFontCandidates)
}

mod ohos_candidates_impl {
    use std::path::PathBuf;

    use craft::ui::fonts::{FontCandidates, SystemCandidates};
    use craft_i18n::Han;

    /// Where OpenHarmony keeps the system's fonts.
    const SYSTEM_FONTS: &str = "/system/fonts";

    /// The scripts of Chinese, Japanese and Korean text (ISO 15924, as the loader passes them):
    /// all covered by the Noto CJK collections.
    const CJK_SCRIPTS: [&str; 4] = ["Hani", "Kana", "Hang", "Bopo"];

    /// The system font candidates on OpenHarmony. [`files`](FontCandidates::files) hands the
    /// loader the system's faces for the script, the CJK collections first — one read covers
    /// every Han region, Kana and Hangul, and the loader re-orders a collection's regional faces
    /// by the Han preference. [`covers`](FontCandidates::covers) stays craft's own character-map
    /// walk.
    #[derive(Clone, Debug, Default)]
    pub(super) struct OhosFontCandidates;

    impl FontCandidates for OhosFontCandidates {
        fn files(&self, script: &str, han: Option<Han>) -> Vec<PathBuf> {
            if CJK_SCRIPTS.contains(&script) {
                return cjk_files(han);
            }
            script_files(script)
        }

        fn covers(&self, data: &[u8], c: char) -> Option<u32> {
            SystemCandidates.covers(data, c)
        }
    }

    /// The CJK candidates: the Noto CJK collections (their faces span every Han region, plus
    /// Kana and Hangul), then the system's own faces, the Han preference ordering the regional
    /// fallbacks as craft's Linux rules do.
    fn cjk_files(han: Option<Han>) -> Vec<PathBuf> {
        let (sans, serif) = match han {
            Some(Han::Traditional | Han::HongKong) => ("HarmonyOS_Sans_TC.ttf", "HarmonyOS_Sans_SC.ttf"),
            _ => ("HarmonyOS_Sans_SC.ttf", "HarmonyOS_Sans_TC.ttf"),
        };
        [
            "NotoSansCJK-Regular.ttc",
            "NotoSerifCJK-Regular.ttc",
            sans,
            serif,
            "FZHeiT-SC-Regular.ttf",
            "FZHeiT-TC-Regular.ttf",
        ]
        .into_iter()
        .map(|name| PathBuf::from(SYSTEM_FONTS).join(name))
        .collect()
    }

    /// The candidates for every other script the system ships a face for: the UI faces first
    /// (their line boxes suit an interface), the text faces after. A script without an entry
    /// has no face on the system; the loader falls through to the next script.
    fn script_files(script: &str) -> Vec<PathBuf> {
        let names: &[&str] = match script {
            "Arab" => &["NotoNaskhArabicUI[wght].ttf", "HarmonyOS_Sans_Naskh_Arabic_UI.ttf", "HarmonyOS_Sans_Naskh_Arabic.ttf"],
            "Armn" => &["NotoSansArmenian[wdth,wght].ttf"],
            "Beng" => &["NotoSansBengaliUI-Regular.ttf", "NotoSansBengali[wdth,wght].ttf"],
            "Cans" => &["NotoSansCanadianAboriginal[wght].ttf"],
            "Cham" => &["NotoSansCham[wght].ttf"],
            "Cher" => &["NotoSansCherokee[wght].ttf"],
            "Copt" => &["NotoSansCoptic-Regular.ttf"],
            "Deva" => &["NotoSansDevanagariUI-Regular.ttf", "NotoSansDevanagari[wdth,wght].ttf"],
            "Ethi" => &["NotoSansEthiopic[wdth,wght].ttf"],
            "Geor" => &["NotoSansGeorgian[wdth,wght].ttf"],
            "Goth" => &["NotoSansGothic-Regular.ttf"],
            "Gujr" => &["NotoSansGujaratiUI-Regular.ttf", "NotoSansGujarati[wdth,wght].ttf"],
            "Guru" => &["NotoSansGurmukhiUI-Regular.ttf", "NotoSansGurmukhi[wdth,wght].ttf"],
            "Hebr" => &["NotoSansHebrew[wdth,wght].ttf"],
            "Khmr" => &["NotoSansKhmer[wdth,wght].ttf"],
            "Knda" => &["NotoSansKannadaUI-Regular.ttf", "NotoSansKannada[wdth,wght].ttf"],
            "Laoo" => &["NotoSansLao[wdth,wght].ttf"],
            "Mlym" => &["NotoSansMalayalamUI-Regular.ttf", "NotoSansMalayalam[wdth,wght].ttf"],
            "Mymr" => &["NotoSansMyanmar[wdth,wght].ttf"],
            "Ogam" => &["NotoSansOgham-Regular.ttf"],
            "Orya" => &["NotoSansOriya[wdth,wght].ttf"],
            "Runr" => &["NotoSansRunic-Regular.ttf"],
            "Sinh" => &["NotoSansSinhalaUI-Regular.ttf", "NotoSansSinhala[wdth,wght].ttf"],
            "Taml" => &["NotoSansTamilUI-Regular.ttf", "NotoSansTamil[wdth,wght].ttf"],
            "Telu" => &["NotoSansTeluguUI-Regular.ttf", "NotoSansTelugu[wdth,wght].ttf"],
            "Tfng" => &["NotoSansTifinagh-Regular.ttf"],
            "Thai" => &["NotoSansThai[wdth,wght].ttf"],
            "Tibt" => &["NotoSerifTibetan[wdth,wght].ttf"],
            "Vaii" => &["NotoSansVai-Regular.ttf"],
            "Yiii" => &["NotoSansYi-Regular.ttf"],
            _ => &[],
        };
        names.iter().map(|name| PathBuf::from(SYSTEM_FONTS).join(name)).collect()
    }
}

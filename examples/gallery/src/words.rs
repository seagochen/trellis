//! The gallery's own words for the fitted-labels example: labels laid out for English, each language's
//! full text where it fits, its `.short` where only that fits, English where neither does. The
//! rest of the gallery is a developer's page and speaks English; Trellis's own words in it follow
//! the language chosen.

use std::sync::OnceLock;

use trellis::i18n::Catalog;

/// The example's messages in the eight languages.
const SOURCES: &[(&str, &str)] = &[
    ("en", "gallery-import = Import images\ngallery-settings = Settings\ngallery-export = Export dataset\n"),
    ("zh-Hans", "gallery-import = 导入图片\ngallery-settings = 设置\ngallery-export = 导出数据集\n"),
    ("zh-Hant-TW", "gallery-import = 匯入圖片\ngallery-settings = 設定\ngallery-export = 匯出資料集\n"),
    (
        "pt-BR",
        "gallery-import = Importar imagens do computador\n    .short = Importar\ngallery-settings = Configurações\n    .short = Ajustes\ngallery-export = Exportar conjunto de dados\n",
    ),
    (
        "es",
        "gallery-import = Importar imágenes del equipo\n    .short = Importar\ngallery-settings = Configuración\n    .short = Ajustes\ngallery-export = Exportar conjunto de datos\n",
    ),
    (
        "ja",
        "gallery-import = コンピューターから画像をインポート\n    .short = インポート\ngallery-settings = 設定\ngallery-export = データセットをエクスポート\n",
    ),
    ("ko", "gallery-import = 이미지 가져오기\ngallery-settings = 설정\ngallery-export = 데이터 세트 내보내기\n"),
    (
        "fr",
        "gallery-import = Importer des images depuis l’ordinateur\n    .short = Importer\ngallery-settings = Paramètres\n    .short = Réglages\ngallery-export = Exporter le jeu de données\n",
    ),
];

/// The example's message ids.
pub const FITTED: &[&str] = &["gallery-import", "gallery-settings", "gallery-export"];

/// The example's messages, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::parse(SOURCES))
}

/// The gallery's words for a shortcut's message id: the id itself made readable.
pub fn shortcut_words(id: &str) -> String {
    let words = id.trim_start_matches("gallery-").replace('-', " ");
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_language_has_english_s_messages() {
        assert_eq!(trellis::i18n::testing::same_messages(super::SOURCES), Ok(()));
    }
}

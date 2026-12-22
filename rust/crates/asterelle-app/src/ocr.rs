//! Reconnaissance du texte d’un scan, faite sur l’ordinateur par l’outil intégré à Windows.
//! Rien n’est envoyé en ligne. Ailleurs que sous Windows, la fonction le dit et ne fait rien.

use asterelle_studios::library::Picture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    French,
    English,
}

#[cfg(windows)]
const NO_TEXT: &str = "Le scan ne contient pas de caractères reconnus.";

#[cfg(not(windows))]
pub fn recognize(_: Picture, _: Language) -> Result<String, String> {
    Err("La reconnaissance de texte utilise l’outil de Windows, absent sur ce système.".into())
}

#[cfg(windows)]
pub fn recognize(picture: Picture, language: Language) -> Result<String, String> {
    use windows::Globalization::Language as Tongue;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::core::HSTRING;

    let (tag, missing) = match language {
        Language::French => ("fr-FR", "Windows n’a pas la lecture de texte en français. Ajoute cette langue dans Paramètres, Heure et langue, puis réessaie."),
        Language::English => ("en-US", "Windows n’a pas la lecture de texte en anglais. Ajoute cette langue dans Paramètres, Heure et langue, puis réessaie."),
    };
    let engine = Tongue::CreateLanguage(&HSTRING::from(tag)).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).map_err(|_| missing)?;
    let read = || -> windows::core::Result<Vec<String>> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&picture.rgba)?;
        let rgba = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Rgba8, picture.width as i32, picture.height as i32)?;
        let bitmap = SoftwareBitmap::Convert(&rgba, BitmapPixelFormat::Bgra8)?;
        let result = engine.RecognizeAsync(&bitmap)?.get()?;
        result.Lines()?.into_iter().map(|l| Ok(l.Text()?.to_string())).collect()
    };
    let text = read().map_err(|_| "La lecture du scan a échoué.")?.join("\n");
    if text.trim().is_empty() { Err(NO_TEXT.into()) } else { Ok(text.trim().to_owned()) }
}

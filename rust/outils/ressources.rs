//! Icône et informations de version des exécutables Windows, partagées par les `build.rs`.

/// `description` : nom affiché par Windows. Le compilateur de ressources n’existe que sur Windows.
pub fn embed(description: &str) {
    println!("cargo:rerun-if-changed=../asterelle-app/asterelle.ico");
    println!("cargo:rerun-if-changed=../../outils/ressources.rs");
    if !cfg!(windows) || std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let icon = "../asterelle-app/asterelle.ico";
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version.split(['.', '-']).filter_map(|p| p.parse::<u16>().ok());
    let numbers: Vec<String> = (0..4).map(|_| parts.next().unwrap_or(0).to_string()).collect();
    let icon = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join(icon).display().to_string().replace('\\', "\\\\");
    let numbers = numbers.join(",");
    let text = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040C04B0"
    BEGIN
      VALUE "FileDescription", "{description}"
      VALUE "ProductName", "Asterelle"
      VALUE "ProductVersion", "{version}"
      VALUE "FileVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x040C, 0x04B0
  END
END
"#
    );
    let file = std::path::Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join("asterelle.rc");
    std::fs::write(&file, text).expect("fichier de ressources");
    embed_resource::compile(&file, embed_resource::NONE).manifest_optional().expect("ressources Windows");
}

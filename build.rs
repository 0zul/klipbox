fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        println!("cargo:rerun-if-changed=Cargo.toml");

        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());

        let parts: Vec<u16> = version
            .split('.')
            .take(3)
            .map(|p| p.parse::<u16>().unwrap_or(0))
            .collect();
        let major = *parts.first().unwrap_or(&0);
        let minor = *parts.get(1).unwrap_or(&0);
        let patch = *parts.get(2).unwrap_or(&0);

        let icon_path = std::path::Path::new(&manifest_dir)
            .join("assets")
            .join("icon.ico")
            .to_string_lossy()
            .replace('\\', "\\\\");

        let rc_contents = format!(
            r#"#pragma code_page(65001)

1 ICON "{icon_path}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "Klipbox\0"
            VALUE "FileDescription", "Klipbox — YouTube, Twitch & Kick VOD Studio\0"
            VALUE "FileVersion", "{version}.0\0"
            VALUE "InternalName", "klipbox\0"
            VALUE "LegalCopyright", "Copyright (c) 2026 Klipbox\0"
            VALUE "OriginalFilename", "klipbox.exe\0"
            VALUE "ProductName", "Klipbox\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
        );

        let rc_path = std::path::Path::new(&out_dir).join("klipbox.rc");
        std::fs::write(&rc_path, rc_contents).expect("failed to write klipbox.rc");
        let _ = embed_resource::compile(&rc_path, embed_resource::NONE);
    }
}

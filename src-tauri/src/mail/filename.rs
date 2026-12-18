//! File names from received mail are untrusted: they can climb out of a
//! folder, use names Windows reserves, or disguise what a file is.

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Types Windows runs or opens as a program or script.
const RISKY: [&str; 38] = [
    "exe",
    "com",
    "scr",
    "bat",
    "cmd",
    "msi",
    "msp",
    "pif",
    "lnk",
    "url",
    "hta",
    "cpl",
    "js",
    "jse",
    "vbs",
    "vbe",
    "wsf",
    "wsh",
    "ps1",
    "psm1",
    "reg",
    "jar",
    "dll",
    "sys",
    "iso",
    "img",
    "vhd",
    "appx",
    "msix",
    "application",
    "gadget",
    "inf",
    "scf",
    "chm",
    "docm",
    "xlsm",
    "pptm",
    "xll",
];

/// Types that are only ever documents or pictures. Even these are opened from
/// a folder marked as downloaded, so Windows applies its own checks.
/// No csv: a spreadsheet program would read its cells as formulas.
const OPENABLE: [&str; 12] = [
    "pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "txt", "docx", "xlsx", "pptx", "tif",
];

const MAX_CHARS: usize = 120;

/// Characters that change how a name reads without being visible.
fn disguises(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// A name that is safe to offer as a suggestion. Never a path.
pub fn safe_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !disguises(*c) && !"<>:\"|?*".contains(*c))
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "attachment".into();
    }
    // Long names are shortened in the middle of the stem, never the extension.
    let name = match trimmed.rsplit_once('.') {
        Some((stem, extension)) if trimmed.chars().count() > MAX_CHARS && extension.len() < 16 => {
            let room = MAX_CHARS.saturating_sub(extension.chars().count() + 1);
            format!(
                "{}.{extension}",
                stem.chars().take(room).collect::<String>()
            )
        }
        _ => trimmed.chars().take(MAX_CHARS).collect(),
    };
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    if RESERVED.iter().any(|r| stem.eq_ignore_ascii_case(r)) {
        format!("_{name}")
    } else {
        name
    }
}

/// Whether opening the file could run code, so saving it should be confirmed.
pub fn is_risky(name: &str) -> bool {
    let name = safe_file_name(name);
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| RISKY.contains(&extension.to_ascii_lowercase().as_str()))
}

/// Whether Relay may hand the file to the program Windows picks for it.
pub fn can_open(name: &str) -> bool {
    safe_file_name(name)
        .rsplit_once('.')
        .is_some_and(|(_, extension)| OPENABLE.contains(&extension.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_never_a_path() {
        assert_eq!(safe_file_name("..\\..\\Windows\\evil.dll"), "evil.dll");
        assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_file_name("C:\\a\\b.txt"), "b.txt");
        assert_eq!(safe_file_name("bill: march?.pdf"), "bill march.pdf");
    }

    #[test]
    fn reserved_empty_and_disguised_names_are_fixed() {
        assert_eq!(safe_file_name("NUL.txt"), "_NUL.txt");
        assert_eq!(safe_file_name("com1"), "_com1");
        assert_eq!(safe_file_name("   "), "attachment");
        assert_eq!(safe_file_name("..."), "attachment");
        assert_eq!(safe_file_name("report.pdf. "), "report.pdf");
        // Right-to-left override makes "gpj.exe" read as "exe.jpg".
        assert_eq!(safe_file_name("photo\u{202E}gpj.exe"), "photogpj.exe");
        assert_eq!(safe_file_name("tab\tname\n.txt"), "tabname.txt");
        assert_eq!(
            safe_file_name("Hóa đơn tháng 12.pdf"),
            "Hóa đơn tháng 12.pdf"
        );
    }

    #[test]
    fn long_names_keep_their_extension() {
        let long = format!("{}.pdf", "a".repeat(500));
        let short = safe_file_name(&long);
        assert_eq!(short.chars().count(), MAX_CHARS);
        assert!(short.ends_with(".pdf"));
    }

    #[test]
    fn only_plain_documents_and_pictures_can_be_opened() {
        for fine in ["a.pdf", "B.JPG", "sheet.xlsx", "Hóa đơn.docx"] {
            assert!(can_open(fine), "{fine}");
        }
        for no in [
            "a.exe",
            "a.pdf.exe",
            "macro.docm",
            "data.csv",
            "a.svg",
            "a.html",
            "a.zip",
            "a.lnk",
            "noext",
            "a.pdf.",
            "a.pdf ",
            "pdf",
        ] {
            // A trailing dot or space is dropped by Windows, so those are the
            // same file as a.pdf; only the ones that change the type matter.
            if matches!(no, "a.pdf." | "a.pdf ") {
                assert!(can_open(no), "{no}");
            } else {
                assert!(!can_open(no), "{no}");
            }
        }
    }

    #[test]
    fn programs_and_scripts_are_risky_whatever_the_case_or_disguise() {
        for risky in [
            "a.exe",
            "A.EXE",
            "invoice.pdf.exe",
            "x.ps1",
            "macro.docm",
            "a.exe.",
        ] {
            assert!(is_risky(risky), "{risky}");
        }
        for fine in ["a.pdf", "photo.jpg", "notes", "exe.txt"] {
            assert!(!is_risky(fine), "{fine}");
        }
    }
}

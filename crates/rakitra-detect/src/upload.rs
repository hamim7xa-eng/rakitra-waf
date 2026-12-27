// SPDX-License-Identifier: AGPL-3.0-only

use rakitra_engine::{Detector, File, Inspection, Match, Source};

/// Which files may be uploaded (DT-10). Extensions are in lower case, without a dot.
#[derive(Debug, Clone, Default)]
pub struct UploadPolicy {
    /// Largest file. `None` leaves it to the limit of the whole body.
    pub max_bytes: Option<usize>,
    /// When not empty, only these extensions are accepted.
    pub allow: Vec<String>,
    /// Refused in addition to the programs and scripts that always are, unless in `allow`.
    pub deny: Vec<String>,
}

/// Checks size, extension and real type of uploaded files.
pub struct Upload(pub UploadPolicy);

/// Files a server or a visitor's computer may run.
const PROGRAMS: [&str; 43] = [
    "php", "php3", "php4", "php5", "php7", "php8", "phtml", "phar", "pht", "phps", "asp", "aspx",
    "ashx", "asmx", "ascx", "cer", "asa", "jsp", "jspx", "jspf", "jsw", "jsv", "war", "cfm", "cgi",
    "pl", "sh", "bash", "bat", "cmd", "com", "exe", "dll", "msi", "scr", "hta", "vbs", "ps1",
    "shtml", "htaccess", "htpasswd", "user.ini", "so",
];

impl Detector for Upload {
    fn inspect(&self, input: &Inspection<'_>) -> Result<Option<Match>, String> {
        let policy = &self.0;
        let named = input.find(&[Source::FileName], |_, name| policy.refuses_name(name))?;
        if named.is_some() {
            return Ok(named);
        }
        for file in &input.files {
            let too_large = policy.max_bytes.is_some_and(|max| file.content.len() > max);
            if too_large || has_wrong_type(input, file) {
                return Ok(Some(Match {
                    location: file.location.clone(),
                }));
            }
        }
        Ok(None)
    }
}

impl UploadPolicy {
    fn refuses_name(&self, name: &[u8]) -> bool {
        if name.is_empty() {
            // A form that was sent without choosing a file.
            return false;
        }
        let name = String::from_utf8_lossy(name).to_ascii_lowercase();
        let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
        // Windows and C based servers cut names here, so what is before it counts as well.
        let cut = name
            .split(['\0', ':', ';', '\n', '\r'])
            .next()
            .unwrap_or_default();
        let hidden = cut.len() != name.len();
        let trimmed = cut.trim_end_matches(['.', ' ', '\u{a0}']);
        let mut parts = trimmed.split('.');
        let stem = parts.next().unwrap_or_default();
        let extensions: Vec<_> = parts.map(str::trim).collect();
        let last = extensions.last().copied().unwrap_or_default();
        let listed = |list: &[String]| list.iter().any(|item| item == last);
        if !self.allow.is_empty() && !listed(&self.allow) {
            return true;
        }
        if listed(&self.deny) || (hidden && !last.is_empty()) {
            return true;
        }
        if listed(&self.allow) && extensions.len() == 1 {
            return false;
        }
        // Apache runs `x.php.jpg` when it does not know the last extension.
        trimmed.ends_with(".user.ini")
            || (stem.is_empty() && matches!(last, "htaccess" | "htpasswd"))
            || trimmed == "web.config"
            || extensions.iter().any(|item| PROGRAMS.contains(item))
    }
}

/// An image or document that starts like something else. Images with the extension of another
/// image format are common and harmless.
fn has_wrong_type(input: &Inspection<'_>, file: &File) -> bool {
    const IMAGES: [&[u8]; 11] = [
        b"\x89PNG",
        b"\xff\xd8\xff",
        b"GIF8",
        b"RIFF",
        b"BM",
        b"II*\0",
        b"MM\0*",
        b"\0\0\x01\0",
        b"\0\0\0",
        b"8BPS",
        b"\xff\x0a",
    ];
    if file.content.is_empty() {
        return false;
    }
    input
        .fields
        .iter()
        .filter(|field| {
            field.location.source == Source::FileName && field.location.name == file.location.name
        })
        .any(|field| {
            let name = field.value().to_ascii_lowercase();
            let is = |list: &[&str]| list.iter().any(|item| name.ends_with(item.as_bytes()));
            let starts = |list: &[&[u8]]| list.iter().any(|magic| file.content.starts_with(magic));
            if is(&[
                ".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".tif", ".tiff", ".ico",
            ]) {
                !starts(&IMAGES)
            } else if is(&[".pdf"]) {
                // Some programs write a few bytes before the header.
                let start = &file.content[..file.content.len().min(1024)];
                memchr::memmem::find(start, b"%PDF-").is_none()
            } else if is(&[".zip", ".docx", ".xlsx", ".pptx"]) {
                // Protected Office documents use the older container format.
                !starts(&[b"PK", b"\xd0\xcf\x11\xe0"])
            } else {
                false
            }
        })
}

#[cfg(test)]
mod tests {
    use rakitra_engine::Request;

    use super::*;
    use crate::testing::request;

    fn upload(policy: UploadPolicy, name: &str, content: &[u8]) -> bool {
        let mut body = format!(
            "--X\r\nContent-Disposition: form-data; name=\"f\"; filename=\"{name}\"\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(content);
        body.extend_from_slice(b"\r\n--X--\r\n");
        request(
            &Upload(policy),
            &Request {
                path: b"/upload",
                headers: &[("content-type", b"multipart/form-data; boundary=X")],
                body: &body,
                ..Request::default()
            },
        )
    }

    #[test]
    fn refuses_programs() {
        for name in [
            "x.php",
            "x.PHP",
            "x.php5",
            "x.phtml",
            "x.php.jpg",
            "x.php.",
            "x.php ",
            "x.php%00.jpg",
            "x.php::$DATA",
            "x.asp;.jpg",
            "../x.jsp",
            ".htaccess",
            ".user.ini",
            "web.config",
            "x.exe",
        ] {
            assert!(upload(UploadPolicy::default(), name, b"x"), "{name}");
        }
        for name in [
            "x.txt",
            "report v1.2.docx.txt",
            "php.txt",
            "x",
            "",
            "foto.final.csv",
        ] {
            assert!(!upload(UploadPolicy::default(), name, b"x"), "{name}");
        }
    }

    #[test]
    fn follows_the_policy() {
        let allow = || UploadPolicy {
            allow: vec!["txt".into(), "exe".into()],
            ..UploadPolicy::default()
        };
        assert!(!upload(allow(), "x.txt", b"x"));
        assert!(!upload(allow(), "x.exe", b"x"));
        assert!(upload(allow(), "x.csv", b"x"));
        assert!(upload(allow(), "x.php.txt", b"x"));
        let deny = UploadPolicy {
            deny: vec!["svg".into()],
            ..UploadPolicy::default()
        };
        assert!(upload(deny, "x.svg", b"<svg/>"));
        let small = |content: &[u8]| {
            let policy = UploadPolicy {
                max_bytes: Some(3),
                ..UploadPolicy::default()
            };
            upload(policy, "x.txt", content)
        };
        assert!(!small(b"123"));
        assert!(small(b"1234"));
    }

    #[test]
    fn compares_the_type_with_the_name() {
        let policy = UploadPolicy::default;
        assert!(upload(policy(), "x.png", b"<html>"));
        assert!(upload(policy(), "x.pdf", b"<script>"));
        assert!(!upload(policy(), "x.png", b"\x89PNG\r\n\x1a\n"));
        assert!(!upload(policy(), "x.jpg", b"\x89PNG\r\n\x1a\n"));
        assert!(!upload(policy(), "x.pdf", b"%PDF-1.7"));
        assert!(!upload(policy(), "x.docx", b"PK\x03\x04"));
    }
}

use crate::load::Loaded;

pub fn caption(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(format!("{}.txt", path)).ok()?;
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub fn describe(path: &str, cur: &Loaded) -> String {
    let name = std::path::Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    if let Some(e) = &cur.error {
        return format!("{} · can't open: {}", name, e);
    }
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let (w, h) = (cur.img.width, cur.img.height);
    format!(
        "{} · {} · {}x{} · {}",
        name,
        cur.format,
        w,
        h,
        human_size(bytes)
    )
}

fn human_size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{} B", bytes),
        1024..1048576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1048576.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitmap::Bitmap;

    #[test]
    fn sizes() {
        assert_eq!(human_size(332), "332 B");
        assert_eq!(human_size(56285), "55.0 KB");
        assert_eq!(human_size(3216739), "3.1 MB");
    }

    #[test]
    fn broken_file_says_why() {
        let cur = Loaded {
            img: Bitmap::new(0, 0),
            format: "",
            error: Some("png chunk is cut short".into()),
        };
        assert_eq!(
            describe("pics/x.png", &cur),
            "x.png · can't open: png chunk is cut short"
        );
    }

    #[test]
    fn caption_is_one_line() {
        let img = std::env::temp_dir().join(format!("riv-caption-{}.png", std::process::id()));
        let txt = format!("{}.txt", img.display());
        std::fs::write(&txt, "a rose\nin the  rain\n").unwrap();
        let got = caption(&img.to_string_lossy());
        std::fs::remove_file(&txt).unwrap();
        assert_eq!(got.as_deref(), Some("a rose in the rain"));
        assert_eq!(caption("/nonexistent/x.png"), None);
    }
}

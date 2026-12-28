// next/prev and their test
pub fn list_files(args: &[String]) -> Vec<String> {
    let mut files = Vec::new();
    for arg in args {
        if !std::path::Path::new(arg).is_dir() {
            files.push(arg.to_string());
            continue;
        }
        let mut in_dir = Vec::new();
        for entry in std::fs::read_dir(arg).unwrap() {
            let path = entry.unwrap().path().to_string_lossy().to_string();
            let lower = path.to_lowercase();
            if [".png", ".jpg", ".jpeg", ".bmp", ".ppm"]
                .iter()
                .any(|e| lower.ends_with(e))
            {
                in_dir.push(path);
            }
        }
        in_dir.sort();
        files.extend(in_dir);
    }
    if files.is_empty() {
        eprintln!("usage: riv <images or folders...>\nno images found");
        std::process::exit(1);
    }
    files
}

pub fn next(i: usize, len: usize) -> usize {
    (i + 1) % len
}

pub fn prev(i: usize, len: usize) -> usize {
    (i + len - 1) % len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_both_ways() {
        assert_eq!(next(0, 3), 1);
        assert_eq!(next(2, 3), 0);
        assert_eq!(prev(0, 3), 2);
        assert_eq!(prev(1, 3), 0);
    }

    #[test]
    fn folders_keep_sorted_images_only() {
        let dir = std::env::temp_dir().join(format!("riv-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["b.PNG", "a.jpg", "a.jpg.txt", "notes.txt"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let d = dir.to_string_lossy().to_string();
        let got = list_files(&[d.clone(), "x.bmp".into()]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            got,
            [format!("{d}/a.jpg"), format!("{d}/b.PNG"), "x.bmp".into()]
        );
    }
}

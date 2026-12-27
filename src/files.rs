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

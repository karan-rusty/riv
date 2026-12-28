use std::path::Path;
use std::process::Command;

fn read_ppm(path: &Path) -> (String, Vec<u8>) {
    let data = std::fs::read(path).unwrap();
    let (mut pos, mut lines) = (0, Vec::new());
    while lines.len() < 3 {
        let end = pos + data[pos..].iter().position(|&b| b == b'\n').unwrap();
        let line = String::from_utf8_lossy(&data[pos..end]).into_owned();
        if !line.starts_with('#') {
            lines.push(line);
        }
        pos = end + 1;
    }
    (lines[1].clone(), data[pos..].to_vec())
}

#[test]
fn fixtures_match_imagemagick() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() || name.ends_with(".txt") {
            continue;
        }
        let out = std::env::temp_dir().join(format!("riv-dump-{name}.ppm"));
        let status = Command::new(env!("CARGO_BIN_EXE_riv"))
            .arg("--dump")
            .arg(&path)
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success(), "{name} didn't decode");
        let (size, got) = read_ppm(&out);
        let (ref_size, want) = read_ppm(&dir.join("ref").join(format!("{name}.ppm")));
        assert_eq!(size, ref_size, "{name}");
        let error: u64 = got
            .iter()
            .zip(&want)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        let mae = error as f64 / want.len() as f64;
        assert!(
            if name.ends_with(".jpg") {
                mae <= 3.0
            } else {
                error == 0
            },
            "{name}: mean error {mae}"
        );
        checked += 1;
    }
    assert!(checked > 0);
}

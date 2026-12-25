use std::{fs, sync::atomic::AtomicBool, time::Instant};
fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let chunk = if std::env::var_os("LARGE_FIXTURE").is_some() {
        65536
    } else {
        4096
    };
    for i in 0..120 {
        let app = root
            .join(if i % 2 == 0 { "skip" } else { "keep" })
            .join(format!("app{i}"));
        let (manifest, artifact) = if i % 3 == 0 {
            ("Cargo.toml", "target")
        } else {
            ("package.json", "node_modules")
        };
        fs::create_dir_all(app.join(artifact)).unwrap();
        fs::write(
            app.join(manifest),
            if manifest == "Cargo.toml" {
                "[package]\nname = \"fixture\"\nversion = \"0.0.0\""
            } else {
                "{}"
            },
        )
        .unwrap();
        for j in 0..60 {
            fs::write(
                app.join(artifact).join(format!("file-{j}")),
                vec![42u8; chunk],
            )
            .unwrap();
        }
    }
    for iteration in 0..4 {
        let now = Instant::now();
        let cancel = AtomicBool::new(false);
        let mut first = None;
        let skip: Vec<_> = if std::env::var_os("SKIP_HALF").is_some() {
            vec![root.join("skip")]
        } else {
            Vec::new()
        };
        let report = devcleaner::workspace(
            vec![root.to_owned()],
            false,
            false,
            &skip,
            &cancel,
            |_| {},
            |_| {},
            |_, _| {
                first.get_or_insert(now.elapsed().as_micros());
            },
        )
        .unwrap();
        let total = now.elapsed().as_micros();
        let verify = Instant::now();
        let mut full_bytes = 0u64;
        for path in report.metadata.keys() {
            full_bytes += devcleaner::safety::inspect(path).unwrap().bytes;
        }
        println!(
            "SAMPLE {iteration} first_us={} total_us={} visited={} discovery_artifact_content_bytes=0 verification_content_bytes={} verification_us={}",
            first.unwrap_or_else(|| now.elapsed().as_micros()),
            total,
            report.visited,
            full_bytes,
            verify.elapsed().as_micros()
        );
    }
}

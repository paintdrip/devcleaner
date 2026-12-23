use std::{fs, sync::atomic::AtomicBool, time::Instant};
fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for i in 0..120 {
        let app = root
            .join(if i % 2 == 0 { "skip" } else { "keep" })
            .join(format!("app{i}"));
        fs::create_dir_all(app.join("dist")).unwrap();
        fs::write(app.join("package.json"), "{}").unwrap();
        for j in 0..60 {
            fs::write(app.join(format!("dist/{j}")), vec![42u8; 4096]).unwrap();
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
        println!(
            "SAMPLE {iteration} first_us={} total_us={} visited={}",
            first.unwrap_or_else(|| now.elapsed().as_micros()),
            now.elapsed().as_micros(),
            report.visited
        );
    }
}

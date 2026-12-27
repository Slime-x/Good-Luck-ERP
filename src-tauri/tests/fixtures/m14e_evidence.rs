use std::{fs, path::Path};

pub fn preserve(profile: &Path, case: &str, before: &str, after: &str) {
    let Some(root) = std::env::var_os("GLF_M14E_CASE_EVIDENCE") else {
        return;
    };
    let target = Path::new(&root).join(case);
    fs::create_dir_all(&target).unwrap();
    for (name, source) in [("original", before), ("effective", after)] {
        fs::copy(
            profile.join("backups").join(source),
            target.join(format!("{name}.sqlite3")),
        )
        .unwrap();
    }
}

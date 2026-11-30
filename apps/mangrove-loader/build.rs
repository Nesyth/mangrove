fn main() {
    let dll = match std::env::var("CARGO_PKG_NAME").as_deref() {
        Ok("mangrove-loader-xinput") => "xinput1_4.dll",
        _ => "winmm.dll",
    };
    println!("cargo:rerun-if-changed=exports.txt");
    let list = std::fs::read_to_string("exports.txt").expect("exports.txt");
    let target = format!(r"\\.\GLOBALROOT\SystemRoot\System32\{dll}");
    let mut directives = String::new();
    for line in list.lines() {
        let mut it = line.split_whitespace();
        let (Some(ordinal), Some(name)) = (it.next(), it.next()) else { continue };
        if name == "-" {
            directives.push_str(&format!(" /EXPORT:mangrove_ordinal_{ordinal}={target}.#{ordinal},@{ordinal},NONAME"));
        } else {
            directives.push_str(&format!(" /EXPORT:{name}={target}.{name},@{ordinal}"));
        }
    }
    let bytes: Vec<String> = directives.bytes().map(|b| b.to_string()).collect();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("directives.rs");
    std::fs::write(
        out,
        format!(
            "#[used]\n#[link_section = \".drectve\"]\nstatic DIRECTIVES: [u8; {}] = [{}];\n",
            bytes.len(),
            bytes.join(", ")
        ),
    )
    .unwrap();
}

//! Compiles the C parts against the libraries scripts/build-linux.sh has prepared (NATIVE_PREFIX). Sound goes through the
//! same file as in the help program.
use std::{env, fmt::Write, fs, path::Path, path::PathBuf};

const HELP: &str = "../selfremote-linux/native";
const PULSE: &str = "libpulse.so.0";

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed={HELP}");
    println!("cargo:rerun-if-env-changed=NATIVE_PREFIX");
    println!("cargo:rerun-if-env-changed=SELFREMOTE_ANY_SERVER");
    let prefix = PathBuf::from(env::var("NATIVE_PREFIX").expect("NATIVE_PREFIX: use scripts/build-linux.sh"));
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    write_lazy(&out);

    let mut c = cc::Build::new();
    c.include(prefix.join("include")).include(&out).include("native").include(HELP).opt_level(3).flag("-Wno-missing-field-initializers").define("_GNU_SOURCE", None);
    let pulse = pkg_config::Config::new().cargo_metadata(false).probe("libpulse").expect("libpulse");
    pulse.include_paths.iter().for_each(|path| { c.include(path); });
    c.file("native/decoder.c").file(format!("{HELP}/sound.c")).file(format!("{HELP}/lazy.c")).file(out.join("lazy_jump.S"));
    c.compile("selfremote_native");

    println!("cargo:rustc-link-search=native={}", prefix.join("lib").display());
    for library in ["avcodec", "swscale", "avutil"] {
        println!("cargo:rustc-link-lib=static={library}");
    }
    println!("cargo:rustc-link-arg=-static-libgcc");
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-lib=dl");
}

/// Only sound is opened at run time here. The numbers of the other libraries stay as in lazy.h, without functions.
fn write_lazy(out: &Path) {
    let functions = fs::read_to_string(format!("{HELP}/lazy-pulse.txt")).unwrap();
    let (mut names, mut jump, mut count) = (String::new(), String::new(), 0);
    for name in functions.split_whitespace() {
        writeln!(names, "  \"{name}\",").unwrap();
        writeln!(jump, ".globl {name}\n.hidden {name}\n.type {name}, @function\n{name}:\n  jmp *lazy_slots+{}(%rip)", count * 8).unwrap();
        count += 1;
    }
    let table = format!(
        "static const char *const lazy_files[LAZY_COUNT][2] = {{{{0}}, {{0}}, {{\"{PULSE}\"}}}};\n\
         static const char *const lazy_names[] = {{\n{names}}};\n\
         static const int lazy_first[LAZY_COUNT + 1] = {{0, 0, 0, {count}}};\n\
         __attribute__((visibility(\"hidden\"))) void *lazy_slots[{count}];\n");
    fs::write(out.join("lazy_table.h"), table).unwrap();
    fs::write(out.join("lazy_jump.S"), format!(".text\n{jump}.section .note.GNU-stack,\"\",@progbits\n")).unwrap();
}

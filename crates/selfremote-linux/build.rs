//! Compiles the C parts against the libraries scripts/build-linux.sh has prepared (NATIVE_PREFIX).
use std::{env, fmt::Write, fs, path::PathBuf};

/// Files and functions of libraries that are opened at run time. The order is that of native/lazy.h.
const LAZY: [(&[&str], &str); 3] = [
    (&["libva.so.2", "libva-drm.so.2"], include_str!("native/lazy-va.txt")),
    (&["libpipewire-0.3.so.0"], include_str!("native/lazy-pipewire.txt")),
    (&["libpulse.so.0"], include_str!("native/lazy-pulse.txt")),
];

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=NATIVE_PREFIX");
    println!("cargo:rerun-if-env-changed=SELFREMOTE_ANY_SERVER");
    let prefix = PathBuf::from(env::var("NATIVE_PREFIX").expect("NATIVE_PREFIX: use scripts/build-linux.sh"));
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    write_lazy(&out);

    let mut c = cc::Build::new();
    c.include(prefix.join("include")).include(&out).include("native").opt_level(3).flag("-Wno-missing-field-initializers");
    c.define("_GNU_SOURCE", None);
    for name in ["libpipewire-0.3", "libpulse"] {
        let found = pkg_config::Config::new().cargo_metadata(false).probe(name).expect(name);
        found.include_paths.iter().for_each(|path| { c.include(path); });
    }
    for file in ["lazy.c", "encoder.c", "sound.c", "screencast.c"] {
        c.file(format!("native/{file}"));
    }
    c.file(out.join("lazy_jump.S")).compile("selfremote_native");
    cc::Build::new().cpp(true).cpp_link_stdlib(None).std("c++14").include(prefix.join("include")).include("native")
        .file("native/software.cpp").compile("selfremote_software");

    println!("cargo:rustc-link-search=native={}", prefix.join("lib").display());
    for library in ["avcodec", "swscale", "avutil", "openh264"] {
        println!("cargo:rustc-link-lib=static={library}");
    }
    // The C++ parts travel with the program.
    println!("cargo:rustc-link-arg=-Wl,--start-group");
    println!("cargo:rustc-link-arg=-l:libstdc++.a");
    println!("cargo:rustc-link-arg=-Wl,--end-group");
    println!("cargo:rustc-link-arg=-static-libgcc");
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-lib=dl");
}

fn write_lazy(out: &std::path::Path) {
    let (mut names, mut files, mut first, mut jump) = (String::new(), String::new(), String::new(), String::new());
    let mut count = 0;
    for (libraries, functions) in LAZY {
        let quoted: Vec<_> = libraries.iter().map(|l| format!("\"{l}\"")).collect();
        writeln!(files, "  {{{}}},", quoted.join(", ")).unwrap();
        write!(first, "{count}, ").unwrap();
        for name in functions.split_whitespace() {
            writeln!(names, "  \"{name}\",").unwrap();
            writeln!(jump, ".globl {name}\n.hidden {name}\n.type {name}, @function\n{name}:\n  jmp *lazy_slots+{}(%rip)", count * 8).unwrap();
            count += 1;
        }
    }
    let table = format!(
        "static const char *const lazy_files[LAZY_COUNT][2] = {{\n{files}}};\n\
         static const char *const lazy_names[] = {{\n{names}}};\n\
         static const int lazy_first[LAZY_COUNT + 1] = {{{first}{count}}};\n\
         __attribute__((visibility(\"hidden\"))) void *lazy_slots[{count}];\n");
    fs::write(out.join("lazy_table.h"), table).unwrap();
    fs::write(out.join("lazy_jump.S"), format!(".text\n{jump}.section .note.GNU-stack,\"\",@progbits\n")).unwrap();
}

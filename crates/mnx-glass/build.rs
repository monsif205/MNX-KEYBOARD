// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Compiles every WGSL shader in shaders/ to SPIR-V at build time (pure Rust, naga).

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{env, fs, path::PathBuf};

const SHADERS: &[&str] = &["scene", "down", "up", "blit", "ui"];

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("shaders");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=shaders");

    for name in SHADERS {
        let path = root.join(format!("{name}.wgsl"));
        let src = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{name}.wgsl parse:\n{}", e.emit_to_string(&src)));
        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name}.wgsl validate:\n{}", e.emit_to_string(&src)));

        let options = spv::Options {
            lang_version: (1, 0),
            flags: spv::WriterFlags::LABEL_VARYINGS,
            ..spv::Options::default()
        };
        let words = spv::write_vec(&module, &info, &options, None)
            .unwrap_or_else(|e| panic!("{name}.wgsl spv: {e}"));
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        fs::write(out.join(format!("{name}.spv")), bytes).unwrap();
    }
}

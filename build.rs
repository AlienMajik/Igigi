use std::env;
use std::fs;
use std::path::Path;

fn main() {
    // === FORCE Cargo to always re-run this script when anything changes ===
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=partitions.csv");

    // === Strong debug output so we can see exactly what is happening ===
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:warning=🚀 BUILD SCRIPT v6 - STARTING");
    println!("cargo:warning=Build script running from: {}", manifest_dir);

    let source = Path::new(&manifest_dir).join("partitions.csv");
    println!("cargo:warning=Looking for partitions.csv at: {}", source.display());

    if source.exists() {
        let out_dir = env::var("OUT_DIR").unwrap();
        let dest = Path::new(&out_dir).join("partitions.csv");
        println!("cargo:warning=Target build directory: {}", out_dir);

        match fs::copy(&source, &dest) {
            Ok(_) => {
                println!("cargo:warning=✅ SUCCESS: partitions.csv copied to build directory");
                println!("cargo:warning=partition table is applied at flash time: espflash flash --partition-table partitions.csv");
            }
            Err(e) => println!("cargo:warning=❌ FAILED to copy partitions.csv: {}", e),
        }
    } else {
        println!("cargo:warning=❌ CRITICAL: partitions.csv NOT FOUND at expected location");
    }

    // === Let embuild finish the ESP-IDF setup (this must stay last) ===
    embuild::espidf::sysenv::output();

    println!("cargo:warning=🚀 BUILD SCRIPT v6 - FINISHED");
}

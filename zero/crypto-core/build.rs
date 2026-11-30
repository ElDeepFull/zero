use std::env;
use std::path::PathBuf;

fn main() {
    // Use the vendored protoc binary so the build works on machines without protoc installed.
    let protoc = protoc_bin_vendored::protoc_bin_path().expect("vendored protoc not available");
    env::set_var("PROTOC", protoc);

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let proto_dir = manifest_dir.join("../proto");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let protos = ["crypto.proto", "ratchet.proto", "psi.proto"];

    for proto in protos {
        println!("cargo:rerun-if-changed={}", proto_dir.join(proto).display());
    }

    prost_build::Config::new()
        .out_dir(&out_dir)
        .compile_protos(
            &protos.map(|p| proto_dir.join(p)),
            std::slice::from_ref(&proto_dir),
        )
        .expect("failed to compile protobuf definitions");
}

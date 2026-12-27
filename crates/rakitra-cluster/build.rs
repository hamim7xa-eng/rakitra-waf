// SPDX-License-Identifier: AGPL-3.0-only
//! The gRPC service is described here instead of in a `.proto` file, so that building does not
//! need `protoc`. The messages are in `src/lib.rs`.

fn main() {
    let sync = tonic_build::manual::Method::builder()
        .name("sync")
        .route_name("Sync")
        .input_type("crate::Report")
        .output_type("crate::Reply")
        .codec_path("tonic_prost::ProstCodec")
        .build();
    let cluster = tonic_build::manual::Service::builder()
        .name("Cluster")
        .package("rakitra.cluster.v1")
        .method(sync)
        .build();
    tonic_build::manual::Builder::new().compile(&[cluster]);
    println!("cargo:rerun-if-changed=build.rs");
}

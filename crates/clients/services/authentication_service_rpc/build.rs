//! Compile `proto/` into tonic + prost code, `rox_rpc` wrappers, and a
//! descriptor set for reflection.

fn main() {
    rox_rpc_build::build();
}

use archon_fuzz::fuzz_parser_rust_target;

/// Standard libFuzzer C entry point.
///
/// # Safety
///
/// `data` must be non-null and point to at least `size` bytes of readable memory.
#[no_mangle]
pub unsafe extern "C" fn LLVMFuzzerTestOneInput(data: *const u8, size: usize) -> i32 {
    if !data.is_null() && size > 0 {
        let slice = std::slice::from_raw_parts(data, size);
        fuzz_parser_rust_target(slice);
    }
    0
}

fn main() {
    use std::io::Read;
    let mut buffer = Vec::new();
    if std::io::stdin().read_to_end(&mut buffer).is_ok() && !buffer.is_empty() {
        fuzz_parser_rust_target(&buffer);
    }
}

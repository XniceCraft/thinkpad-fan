fn main() {
    if let Err(error) =
        embed_resource::compile("assets/thinkpad-fan.rc", embed_resource::NONE).manifest_optional()
    {
        println!("cargo:warning={error}");
    }
}

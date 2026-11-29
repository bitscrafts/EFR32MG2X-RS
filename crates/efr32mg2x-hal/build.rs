//! The only thing this crate has to say to the linker is the defmt section.

fn main() {
    // The defmt section the probe reads the format strings from. -Tdefmt.x belongs to the targets that log, and putting it
    // in .cargo/config.toml broke every other crate's examples: they have no defmt build script to provide the script
    // file. Emitted here it reaches this crate's examples and nothing else.
    println!("cargo:rustc-link-arg-examples=-Tdefmt.x");

    // `memory.x` is **not** emitted here, and the omission is the point: until 2026-11-27 this crate copied its own 1472K
    // layout into the link search path while `efr32mg2x-pac` copied a 1512K one, and the linker took the first match -- so
    // the reservation for NVM3 was silently ignored in every image, and a product whose code grew past 0x08176000 would
    // have written its bonds on top of itself. One crate in the graph provides the layout: the PAC. A crate that wants a
    // different one passes its own `-Tmemory.x`, which is a visible decision rather than a race.
    //
    // `device.x` is **not** copied here either, for the same reason. This crate shipped a byte-identical copy of the PAC's
    // plus its own `cargo:rustc-link-search`, so the same weak vector table reached the link path twice, and a divergent
    // edit to either copy would have been resolved by whichever directory the linker searched first, silently. The PAC
    // owns the vector table; an image that wants a different one passes `-Tdevice.x` explicitly.
}

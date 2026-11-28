# `apps/` is not the HAL

The HAL is `crates/efr32mg2x-hal`. Nothing in this directory is part of it, and nothing here is published: the
abstraction lives in the crates, and an application is what consumes them.

`dosimeter-ble/` is product firmware — a noise dosimeter that broadcasts its reading over Bluetooth. It lives in this
checkout because it is built from these crates, and it is **excluded** from the workspace (`Cargo.toml`, `exclude`)
because it depends on `dosimeter-mg24`, a separate project outside this repository, by that project's own rule: the model is data and the BSP is hardware, and mixing them would put training data in a hardware
repository. A `path` dependency that points outside the checkout breaks the workspace load on any machine that does not
have that tree — measured on CI on 2026-11-27, where every job failed to read the manifest it does not have.

Two consequences, both deliberate:

- **A clone of this repository builds, without the dosimeter project.** The application is skipped, not the workspace.
- **This directory is not covered by the HAL's gate.** Its warnings and its build state are the application's own
  business; a release of the HAL is not delayed by them, and they are not counted as evidence about the HAL.

If you are looking for the drivers, the BSP, or the radio: they are in `crates/`. If you are looking for the dosimeter: the model is its own project (see `docs/03-development/SPEC-DOSIMETER-MG24.md`),
and this is the firmware that runs on the board.

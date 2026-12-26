//! The program itself, run with command lines that end before any window, built as one test binary.
#![allow(clippy::disallowed_methods)] // the clock of the machine, for deadlines
mod command_line;
#[cfg(windows)]
mod opengl_probe_copy;
mod run;

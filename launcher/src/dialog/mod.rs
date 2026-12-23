//! As janelas do sistema para escolher uma pasta (a do jogo do usuário) ou um arquivo (o motor, a capa).

#[cfg(windows)]
#[path = "win.rs"]
mod plataforma;
#[cfg(not(windows))]
#[path = "linux.rs"]
mod plataforma;

pub use plataforma::{pick_file, pick_folder, save_file};

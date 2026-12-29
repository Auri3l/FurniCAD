pub mod cabinet;
pub mod cam;
pub mod erp;
pub mod room;

pub use cabinet::*;
pub use cam::*;
pub use erp::*;
pub use room::*;

pub(super) fn default_true() -> bool {
    true
}
